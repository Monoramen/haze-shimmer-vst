use super::envelope::{Envelope, EnvelopeShape};
use super::ring_buffer::RingBuffer;

#[derive(Clone, Copy)]
pub struct Grain {
    pub active: bool,
    pub current_delay: f64, // Текущая задержка от write head
    pub speed: f64,
    /// Position inside the grain, 0..1.
    pub phase: f64,
    phase_step: f64,
    envelope: Envelope,
    gain: f32,
}

impl Grain {
    // Для инициализации (вызывается в GrainPool::spawn)
    pub fn new(start_delay: f64, length: f64, speed: f64, env: EnvelopeShape, gain: f32) -> Self {
        Self {
            active: true,
            current_delay: start_delay,
            speed,
            phase: 0.0,
            phase_step: 1.0 / length,
            envelope: Envelope::new(env),
            gain,
        }
    }

    pub fn inactive() -> Self {
        Self {
            active: false,
            ..Self::new(0.0, 1.0, 1.0, EnvelopeShape::default(), 0.0)
        }
    }

    /// One stereo sample. Both channels share the read position and the window.
    #[inline]
    pub fn tick(&mut self, buffer: &RingBuffer) -> (f32, f32) {
        // Cubic interpolation needs 2 samples of lookahead past the read
        // position. If the grain has caught up to the write head,
        // bail out silently instead of reading unwritten data → click.
        if !self.active || self.phase >= 1.0 || self.current_delay < 2.0 {
            self.active = false;
            return (0.0, 0.0);
        }

        let (left, right) = buffer.read_cubic(self.current_delay);
        let level = self.envelope.at(self.phase as f32) * self.gain;

        // The write head advances by one sample before the next tick.
        self.current_delay += 1.0 - self.speed;
        self.phase += self.phase_step;

        (left * level, right * level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_tracks_the_moving_write_head() {
        for ratio in [0.5, 1.0, 2.0] {
            let mut buffer = RingBuffer::with_min_capacity(512);
            for i in 0..256 {
                buffer.write(i as f32, -(i as f32));
            }
            let mut grain = Grain::new(
                200.0,
                64.0,
                ratio,
                EnvelopeShape {
                    attack: 0.0,
                    hold: 0.9,
                    ..Default::default()
                },
                1.0,
            );
            for i in 0..32 {
                buffer.write((256 + i) as f32, -((256 + i) as f32));
                let (left, right) = grain.tick(&buffer);
                assert_eq!(left, 56.0 + i as f32 * ratio as f32);
                assert_eq!(right, -left);
            }
        }
    }

    #[test]
    fn classic_matches_previous_delay_motion() {
        let mut buffer = RingBuffer::with_min_capacity(4096);
        for i in 0..2048 {
            buffer.write((i as f32 * 0.07).sin(), 0.0);
        }
        let ratio = 2.0_f64.powf(7.0 / 12.0);
        let shape = EnvelopeShape::default();
        let envelope = Envelope::new(shape);
        let mut grain = Grain::new(1000.0, 512.0, ratio + 1.0, shape, 0.7);
        let mut old_delay = 1000.0;
        for age in 0..512 {
            buffer.write((age as f32 * 0.11).sin(), 0.0);
            let expected = buffer.read_cubic(old_delay).0 * envelope.at(age as f32 / 512.0) * 0.7;
            assert!((grain.tick(&buffer).0 - expected).abs() < 1e-5);
            old_delay -= ratio;
        }
        assert_eq!(grain.tick(&buffer), (0.0, 0.0));
        assert!(!grain.active);
    }
}
