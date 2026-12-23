use std::f32::consts::{PI, TAU};

/// Smoothing coefficient of a one-pole low-pass.
pub fn one_pole_coeff(cutoff_hz: f32, sample_rate: f32) -> f32 {
    let fc = cutoff_hz.clamp(20.0, sample_rate * 0.49);
    1.0 - (-TAU * fc / sample_rate).exp()
}

pub struct OnePoleLP {
    a: f32,
    z: f32,
}

impl OnePoleLP {
    pub fn new() -> Self {
        Self { a: 1.0, z: 0.0 }
    }

    pub fn reset(&mut self) {
        self.z = 0.0;
    }

    pub fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate: f32) {
        self.a = one_pole_coeff(cutoff_hz, sample_rate);
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.z += self.a * (x - self.z);
        self.z
    }
}

pub struct OnePoleHP {
    lp: OnePoleLP,
}

impl OnePoleHP {
    pub fn new() -> Self {
        Self {
            lp: OnePoleLP::new(),
        }
    }

    pub fn reset(&mut self) {
        self.lp.reset();
    }

    pub fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate: f32) {
        self.lp.set_cutoff(cutoff_hz, sample_rate);
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        x - self.lp.process(x)
    }
}

pub struct DcBlocker {
    x1: f32,
    y1: f32,
    r: f32,
}

impl DcBlocker {
    /// Corner frequency; gives the classic r = 0.995 at 48 kHz.
    const CUTOFF_HZ: f32 = 38.3;

    pub fn new(sample_rate: f32) -> Self {
        Self {
            x1: 0.0,
            y1: 0.0,
            r: (-TAU * Self::CUTOFF_HZ / sample_rate).exp(),
        }
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
}

/// Fourth-order Butterworth low-pass on a stereo pair, built from two state-variable
/// sections, which stay click-free while the cutoff moves.
///
/// Reading a buffer `speed` times faster lifts everything above Nyquist / speed past Nyquist,
/// where it folds back as inharmonic noise. This removes that band beforehand.
pub struct AntiAlias {
    sample_rate: f32,
    speed: f32,
    stages: [SvfCoeffs; 2],
    state: [[[f32; 2]; 2]; 2],
}

#[derive(Clone, Copy, Default)]
struct SvfCoeffs {
    a1: f32,
    a2: f32,
    a3: f32,
}

impl AntiAlias {
    /// 1/Q of the two Butterworth sections.
    const DAMPING: [f32; 2] = [1.847_759, 0.765_367];

    pub fn new(sample_rate: f32) -> Self {
        let mut filter = Self {
            sample_rate,
            speed: 0.0,
            stages: [SvfCoeffs::default(); 2],
            state: [[[0.0; 2]; 2]; 2],
        };
        filter.set_speed(1.0);
        filter
    }

    pub fn reset(&mut self) {
        self.state = [[[0.0; 2]; 2]; 2];
    }

    /// `speed` is the fastest rate at which the filtered signal will be read back.
    #[inline]
    pub fn set_speed(&mut self, speed: f32) {
        if speed == self.speed {
            return;
        }
        self.speed = speed;
        let cutoff = self.sample_rate * (0.42 / speed.max(0.01)).min(0.45);
        let g = (PI * cutoff / self.sample_rate).tan();
        self.stages = Self::DAMPING.map(|k| {
            let a1 = 1.0 / (1.0 + g * (g + k));
            SvfCoeffs {
                a1,
                a2: g * a1,
                a3: g * g * a1,
            }
        });
    }

    #[inline]
    pub fn process(&mut self, left: f32, right: f32) -> (f32, f32) {
        let mut x = [left, right];
        for (c, [ic1, ic2]) in self.stages.iter().zip(&mut self.state) {
            for ch in 0..2 {
                let v3 = x[ch] - ic2[ch];
                let v1 = c.a1 * ic1[ch] + c.a2 * v3;
                let v2 = ic2[ch] + c.a2 * ic1[ch] + c.a3 * v3;
                ic1[ch] = 2.0 * v1 - ic1[ch];
                ic2[ch] = 2.0 * v2 - ic2[ch];
                x[ch] = v2;
            }
        }
        (x[0], x[1])
    }
}

/// Smooth saturator x / (1 + |x|): unity slope at zero, output always within ±1.
/// Gentler and earlier than tanh — 0.5 already comes out as 0.33.
#[inline]
pub fn soft_clip(x: f32) -> f32 {
    x / (1.0 + x.abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gain_at(speed: f32, hz: f32) -> f32 {
        let sample_rate = 48_000.0;
        let mut filter = AntiAlias::new(sample_rate);
        filter.set_speed(speed);
        let mut peak = 0.0f32;
        for i in 0..9600 {
            let (l, r) = filter.process((TAU * hz * i as f32 / sample_rate).sin(), 0.0);
            assert_eq!(r, 0.0);
            if i > 4800 {
                peak = peak.max(l.abs());
            }
        }
        peak
    }

    #[test]
    fn anti_alias_keeps_the_audible_band_and_removes_what_would_fold() {
        assert!(gain_at(1.0, 10_000.0) > 0.98);
        assert!(gain_at(2.0, 5_000.0) > 0.98);
        assert!(gain_at(2.0, 18_000.0) < 0.12);
        assert!(gain_at(4.0, 9_000.0) < 0.15);
    }

    #[test]
    fn dc_blocker_corner_does_not_depend_on_sample_rate() {
        for sample_rate in [44_100.0, 48_000.0, 192_000.0] {
            let mut dc = DcBlocker::new(sample_rate);
            let samples = (sample_rate / (TAU * DcBlocker::CUTOFF_HZ)) as usize;
            let output = (0..samples).fold(0.0, |_, _| dc.process(1.0));
            assert!((output - (-1.0f32).exp()).abs() < 0.01, "{output}");
        }
    }
}
