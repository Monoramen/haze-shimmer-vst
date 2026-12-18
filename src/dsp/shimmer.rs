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

    pub fn process(
        &mut self,
        left: &RingBuffer,
        right: &RingBuffer,
        size: f64,
        semitones: f64,
    ) -> (f32, f32) {
        let size = size.max(4.0);
        let phase_a = self.phase;
        let phase_b = (phase_a + 0.5).fract();
        let weight = (0.5 - 0.5 * (std::f64::consts::TAU * phase_a).cos()) as f32;
        let read = |buffer: &RingBuffer| {
            buffer.read_cubic(2.0 + phase_a * size) * weight
                + buffer.read_cubic(2.0 + phase_b * size) * (1.0 - weight)
        };
        let output = (read(left), read(right));
        let ratio = 2.0_f64.powf(semitones / 12.0);
        self.phase = (self.phase + (1.0 - ratio) / size).rem_euclid(1.0);
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_signal_is_preserved_across_pitch_and_wraps() {
        let mut buffer = RingBuffer::with_min_capacity(1024);
        for _ in 0..1024 {
            buffer.write(0.5);
        }
        for pitch in [-36.0, 0.0, 12.0, 36.0] {
            let mut shifter = SmoothShifter::new();
            for _ in 0..4096 {
                let (left, right) = shifter.process(&buffer, &buffer, 128.0, pitch);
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
            buffer.write((std::f64::consts::TAU * t / 100.0).sin() as f32);
            let (output, _) = shifter.process(&buffer, &buffer, 1000.0, 12.0);
            if i >= 2000 {
                correlation += output as f64 * (std::f64::consts::TAU * t / 50.0).sin();
                energy += (output as f64).powi(2);
            }
        }
        assert!(correlation.abs() / (energy * 5000.0).sqrt() > 0.9);
    }
}
