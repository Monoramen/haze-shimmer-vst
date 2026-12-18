use super::envelope::{self, EnvelopeShape};
use super::ring_buffer::RingBuffer;

#[derive(Clone, Copy)]
pub struct Grain {
    pub active: bool,
    pub current_delay: f64, // Текущая задержка от write head
    pub age: f64,
    pub length: f64,
    pub speed: f64,
    pub envelope: EnvelopeShape,
    pub gain: f32,
}

impl Grain {
    pub const INACTIVE: Self = Self {
        active: false,
        current_delay: 0.0,
        age: 0.0,
        length: 0.0,
        speed: 1.0,
        envelope: EnvelopeShape {
            attack: 0.5,
            hold: 0.0,
            attack_curve: 0.0,
            release_curve: 0.0, // или 1.0, как было в вашем примере
        },
        gain: 0.0,
    };
    // Для инициализации (вызывается в GrainPool::spawn)
    pub fn new(start_delay: f64, length: f64, speed: f64, env: EnvelopeShape, gain: f32) -> Self {
        Self {
            active: true,
            current_delay: start_delay,
            age: 0.0,
            length,
            speed,
            envelope: env,
            gain,
        }
    }

    #[inline]
    pub fn tick(&mut self, buffer: &RingBuffer) -> f32 {
        if !self.active {
            return 0.0;
        }

        if self.age >= self.length {
            self.active = false;
            return 0.0;
        }

        // Cubic interpolation needs 2 samples of lookahead past the read
        // position. If the grain has caught up to the write head,
        // bail out silently instead of reading unwritten data → click.
        if self.current_delay < 2.0 {
            self.active = false;
            return 0.0;
        }

        let sample = buffer.read_cubic(self.current_delay);

        // Применяем огибающую
        let phase = (self.age / self.length) as f32;
        let env = envelope::evaluate(self.envelope, phase);

        // The write head advances by one sample before the next tick.
        self.current_delay += 1.0 - self.speed;
        self.age += 1.0;

        sample * env * self.gain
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
                buffer.write(i as f32);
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
                buffer.write((256 + i) as f32);
                let sample = grain.tick(&buffer);
                if i > 0 {
                    assert_eq!(sample, 56.0 + i as f32 * ratio as f32);
                }
            }
        }
    }

    #[test]
    fn classic_matches_previous_delay_motion() {
        let mut buffer = RingBuffer::with_min_capacity(4096);
        for i in 0..2048 {
            buffer.write((i as f32 * 0.07).sin());
        }
        let ratio = 2.0_f64.powf(7.0 / 12.0);
        let envelope = EnvelopeShape::default();
        let mut grain = Grain::new(1000.0, 512.0, ratio + 1.0, envelope, 0.7);
        let mut old_delay = 1000.0;
        for age in 0..512 {
            buffer.write((age as f32 * 0.11).sin());
            let expected = buffer.read_cubic(old_delay)
                * envelope::evaluate(envelope, age as f32 / 512.0)
                * 0.7;
            assert!((grain.tick(&buffer) - expected).abs() < 1e-5);
            old_delay -= ratio;
        }
    }
}
