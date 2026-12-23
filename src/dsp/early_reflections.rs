use super::delay_line::{DelayBank, Taps};

const NUM_TAPS: usize = 8;

// L channel: отражения от левой/передней стены.
const TAP_DELAYS_L_MS: [f32; NUM_TAPS] = [5.0, 11.3, 18.7, 27.4, 36.1, 47.8, 61.2, 76.5];
// R channel: сдвинуты на ~3 мс — имитирует другое расстояние до правой стены.
const TAP_DELAYS_R_MS: [f32; NUM_TAPS] = [8.1, 14.6, 22.0, 31.3, 40.7, 52.4, 65.9, 81.2];

// Экспоненциальное затухание: gain[i] = exp(-i * 0.18)
const TAP_GAINS: [f32; NUM_TAPS] = [0.835, 0.698, 0.583, 0.487, 0.407, 0.340, 0.284, 0.237];

/// Longest stretch of the tap pattern. Beyond it only the late tail keeps growing.
const MAX_SCALE: f32 = 4.0;

pub struct EarlyReflections {
    lines: DelayBank<2>,
    taps_l: Taps<NUM_TAPS>,
    taps_r: Taps<NUM_TAPS>,
    sample_rate: f32,
}

impl EarlyReflections {
    pub fn new(sample_rate: f32) -> Self {
        let max_ms = TAP_DELAYS_R_MS[NUM_TAPS - 1] * MAX_SCALE;
        let max_samples = (max_ms * 0.001 * sample_rate).ceil() as usize;
        let mut early = Self {
            lines: DelayBank::new(max_samples),
            taps_l: Taps::new(TAP_DELAYS_L_MS),
            taps_r: Taps::new(TAP_DELAYS_R_MS),
            sample_rate,
        };
        early.configure(1.0);
        early
    }

    pub fn reset(&mut self) {
        self.lines.clear();
    }

    pub fn configure(&mut self, time_scale: f32) {
        let samples_per_ms = time_scale.clamp(0.1, MAX_SCALE) * 0.001 * self.sample_rate;
        self.taps_l = Taps::new(TAP_DELAYS_L_MS.map(|ms| ms * samples_per_ms));
        self.taps_r = Taps::new(TAP_DELAYS_R_MS.map(|ms| ms * samples_per_ms));
    }

    /// Returns (early_l, early_r). Each channel has its own tap pattern for true stereo.
    #[inline]
    pub fn process(&mut self, input_l: f32, input_r: f32) -> (f32, f32) {
        self.lines.write([input_l, input_r]);

        let mut out_l = 0.0;
        let mut out_r = 0.0;
        for (i, gain) in TAP_GAINS.into_iter().enumerate() {
            out_l += self.lines.read_tap(0, &self.taps_l, i) * gain;
            out_r += self.lines.read_tap(1, &self.taps_r, i) * gain;
        }
        (out_l, out_r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taps_stay_separate_at_every_tail_time() {
        for sample_rate in [44_100.0, 48_000.0, 192_000.0] {
            let mut early = EarlyReflections::new(sample_rate);
            for scale in [0.1, 1.0, 4.0, 12.5] {
                early.reset();
                early.configure(scale);
                let longest = (0.33 * sample_rate) as usize;
                let peak = (0..longest)
                    .map(|i| early.process(if i == 0 { 1.0 } else { 0.0 }, 0.0).0)
                    .fold(0.0, f32::max);
                assert!(peak <= TAP_GAINS[0] + 1e-3, "{sample_rate} {scale}: {peak}");
            }
        }
    }
}
