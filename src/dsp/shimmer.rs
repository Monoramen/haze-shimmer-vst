use nih_plug::prelude::Enum;

use super::ring_buffer::RingBuffer;

#[derive(Enum, Clone, Copy, PartialEq, Eq)]
pub enum ShimmerMode {
    Granular,
    Smooth,
}

/// Two moving read heads with complementary Hann windows.
pub struct SmoothShifter {
    phase: f64,
}

impl SmoothShifter {
    pub fn new() -> Self {
        Self { phase: 0.0 }
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// `ratio` is the playback speed: 2 is an octave up.
    #[inline]
    pub fn process(&mut self, buffer: &RingBuffer, size: f64, ratio: f64) -> (f32, f32) {
        let size = size.max(4.0);
        let phase_a = self.phase;
        let phase_b = (phase_a + 0.5).fract();
        let weight = (0.5 - 0.5 * (std::f64::consts::TAU * phase_a).cos()) as f32;
        let a = buffer.read_cubic(2.0 + phase_a * size);
        let b = buffer.read_cubic(2.0 + phase_b * size);
        self.phase = (self.phase + (1.0 - ratio) / size).rem_euclid(1.0);
        (
            a.0 * weight + b.0 * (1.0 - weight),
            a.1 * weight + b.1 * (1.0 - weight),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_signal_is_preserved_across_pitch_and_wraps() {
        let mut buffer = RingBuffer::with_min_capacity(1024);
        for _ in 0..1024 {
            buffer.write(0.5, 0.5);
        }
        for ratio in [0.125, 1.0, 2.0, 8.0] {
            let mut shifter = SmoothShifter::new();
            for _ in 0..4096 {
                let (left, right) = shifter.process(&buffer, 128.0, ratio);
                assert!((left - 0.5).abs() < 1e-6);
                assert_eq!(left, right);
            }
        }
    }

    #[test]
    fn octave_up_tracks_input_frequency() {
        let mut buffer = RingBuffer::with_min_capacity(4096);
        let mut shifter = SmoothShifter::new();
        let mut correlation = 0.0_f64;
        let mut energy = 0.0_f64;
        for i in 0..12000 {
            let t = i as f64;
            buffer.write((std::f64::consts::TAU * t / 100.0).sin() as f32, 0.0);
            let (output, _) = shifter.process(&buffer, 1000.0, 2.0);
            if i >= 2000 {
                correlation += output as f64 * (std::f64::consts::TAU * t / 50.0).sin();
                energy += (output as f64).powi(2);
            }
        }
        assert!(correlation.abs() / (energy * 5000.0).sqrt() > 0.9);
    }
}
