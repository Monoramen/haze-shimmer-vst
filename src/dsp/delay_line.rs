/// Samples repeated past the end, so four neighbours are always contiguous in memory.
const GUARD: usize = 3;
/// Spacing between the lines of a bank on top of their length. It covers the guard and keeps
/// the write positions from competing for the same cache sets.
const PADDING: usize = 64;

/// `N` delay lines that are written together.
pub struct DelayBank<const N: usize> {
    data: Vec<f32>,
    stride: usize,
    write_pos: usize,
    mask: usize,
    written: usize,
}

impl<const N: usize> DelayBank<N> {
    /// Holds delays up to `max_delay` samples, interpolation neighbours included.
    pub fn new(max_delay: usize) -> Self {
        let cap = (max_delay + GUARD).next_power_of_two();
        let stride = cap + PADDING;
        Self {
            data: vec![0.0; stride * N],
            stride,
            write_pos: 0,
            mask: cap - 1,
            written: 0,
        }
    }

    /// Constant time: samples older than the last clear read back as silence.
    pub fn clear(&mut self) {
        self.write_pos = 0;
        self.written = 0;
    }

    #[inline]
    pub fn write(&mut self, frame: [f32; N]) {
        for (line, x) in frame.into_iter().enumerate() {
            self.data[line * self.stride + self.write_pos] = x;
        }
        if self.write_pos < GUARD {
            let guard = self.write_pos + self.mask + 1;
            for (line, x) in frame.into_iter().enumerate() {
                self.data[line * self.stride + guard] = x;
            }
        }
        self.write_pos = (self.write_pos + 1) & self.mask;
        self.written = (self.written + 1).min(self.mask + 1);
    }

    /// The sample written `delay` writes ago; 1 is the latest.
    #[inline]
    pub fn read_whole(&self, line: usize, delay: usize) -> f32 {
        if delay <= self.written {
            self.data[line * self.stride + (self.write_pos.wrapping_sub(delay) & self.mask)]
        } else {
            0.0
        }
    }

    /// Fractional read with cubic interpolation. The delay is at least 2 samples.
    #[inline]
    pub fn read(&self, line: usize, delay_samples: f32) -> f32 {
        self.read_tap(line, &Taps::new([delay_samples]), 0)
    }

    /// Reads `line` at the position `taps[i]`.
    #[inline]
    pub fn read_tap<const M: usize>(&self, line: usize, taps: &Taps<M>, i: usize) -> f32 {
        let oldest = taps.oldest[i] as usize;
        let [w0, w1, w2, w3] = &taps.weights;
        let weights = [w0[i], w1[i], w2[i], w3[i]];
        if oldest > self.written {
            return self.read_young(line, oldest, weights);
        }
        let start = line * self.stride + (self.write_pos.wrapping_sub(oldest) & self.mask);
        let s = &self.data[start..start + 4];
        s[0] * weights[0] + s[1] * weights[1] + s[2] * weights[2] + s[3] * weights[3]
    }

    /// Part of the neighbourhood predates the last clear.
    #[cold]
    fn read_young(&self, line: usize, oldest: usize, weights: [f32; 4]) -> f32 {
        (0..4)
            .map(|i| self.read_whole(line, oldest - i) * weights[i])
            .sum()
    }
}

/// Fractional read positions with their interpolation weights worked out, which is the
/// expensive half of a read. Positions that stand still can keep theirs.
#[derive(Clone)]
pub struct Taps<const N: usize> {
    /// Delay of the oldest of the four neighbours.
    oldest: [i32; N],
    /// Oldest to newest neighbour, one array per neighbour so they compute in SIMD lanes.
    weights: [[f32; N]; 4],
}

impl<const N: usize> Taps<N> {
    #[inline]
    pub fn new(delays: [f32; N]) -> Self {
        const MAX_DELAY: f32 = (1 << 30) as f32;
        let mut oldest = [0i32; N];
        let mut frac = [0.0f32; N];
        for i in 0..N {
            // `max` first: unlike `clamp` it also turns NaN into a valid position.
            #[allow(clippy::manual_clamp)]
            let delay = delays[i].max(2.0).min(MAX_DELAY);
            // SAFETY: `delay` is within 2..=2^30, which fits an i32. The checked cast costs
            // more than the whole interpolation because it keeps the loop from vectorising.
            let whole = unsafe { delay.to_int_unchecked::<i32>() };
            frac[i] = delay - whole as f32;
            oldest[i] = whole + 2;
        }
        // Larger delays are older samples, so the fraction moves towards the older side.
        let [w_newer, w_here, w_older, w_oldest] = catmull_rom_weights(frac);
        Self {
            oldest,
            weights: [w_oldest, w_older, w_here, w_newer],
        }
    }
}

/// Catmull-Rom weights of the samples at -1, 0, 1 and 2 for reading at `t` in 0..1.
#[inline]
pub fn catmull_rom_weights<const N: usize>(t: [f32; N]) -> [[f32; N]; 4] {
    let mut w = [[0.0; N]; 4];
    for i in 0..N {
        let t = t[i];
        let u = 1.0 - t;
        let half = 0.5 * t * u;
        w[0][i] = -half * u;
        w[1][i] = u * (1.0 + t - 1.5 * t * t);
        w[2][i] = t * (1.0 + u - 1.5 * u * u);
        w[3][i] = -half * t;
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_discards_old_samples_including_interpolation_neighbors() {
        let mut line = DelayBank::<1>::new(5);
        for _ in 0..8 {
            line.write([1.0]);
        }
        line.clear();
        line.write([0.0]);
        for delay in [2.0, 2.5, 3.0, 5.0] {
            assert_eq!(line.read(0, delay), 0.0);
        }
        line.write([0.5]);
        assert_eq!(line.read_whole(0, 1), 0.5);
        assert_eq!(line.read(0, 2.0), 0.0);
        line.write([0.0]);
        assert_eq!(line.read(0, 2.0), 0.5);
    }

    #[test]
    fn fractional_delay_is_continuous_and_exact_on_a_ramp() {
        let mut bank = DelayBank::<2>::new(50);
        let mut newest = 0.0;
        for _ in 0..200 {
            newest += 1.0;
            bank.write([newest, -newest]);
            if newest < 60.0 {
                continue;
            }
            for i in 0..480 {
                let delay = 2.0 + i as f32 * 0.1;
                let expected = newest + 1.0 - delay;
                assert!((bank.read(0, delay) - expected).abs() < 1e-3, "{delay}");
                assert!((bank.read(1, delay) + expected).abs() < 1e-3, "{delay}");
            }
        }
    }

    #[test]
    fn invalid_positions_stay_in_bounds() {
        let mut line = DelayBank::<1>::new(8);
        for delay in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -5.0, 1e9] {
            line.write([1.0]);
            assert!(line.read(0, delay).is_finite());
        }
    }

    /// The reverb recirculates through this interpolator, so it must never amplify.
    #[test]
    fn interpolation_stays_below_unity_gain() {
        for t in 0..=50 {
            let weights = catmull_rom_weights([t as f32 / 50.0]);
            for w in 0..=200 {
                let w = w as f64 / 200.0 * std::f64::consts::PI;
                let (mut re, mut im) = (0.0, 0.0);
                for i in 0..4 {
                    re += weights[i][0] as f64 * (w * i as f64).cos();
                    im += weights[i][0] as f64 * (w * i as f64).sin();
                }
                assert!(re.hypot(im) <= 1.0 + 1e-3, "t {t}, w {w}: {}", re.hypot(im));
            }
        }
    }
}
