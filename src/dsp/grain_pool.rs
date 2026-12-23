use super::envelope::EnvelopeShape;
use super::grain::Grain;
use super::ring_buffer::RingBuffer;
use super::rng::Rng;
use nih_plug::prelude::Enum;

pub const MAX_GRAINS: usize = 64;

#[derive(Enum, Clone, Copy, PartialEq, Eq)]
pub enum PitchMode {
    Classic,
    Tuned,
    Orbit,
}

pub const ORBIT_OFFSETS: [f64; 4] = [0.0, -5.0, -12.0, -5.0];

pub struct GrainParams {
    pub mode: PitchMode,
    pub size_samples: f64,
    /// Pitch shift in semitones. speed = 2^(st/12).
    pub semitones: f64,
    pub density_hz: f32,
    pub envelope: EnvelopeShape,
    pub position_jitter: f32,
    /// Fine detuning in cents (±). Kept small to preserve tonal clarity.
    pub pitch_jitter_cents: f32,
    pub sample_rate: f32,
}

impl GrainParams {
    #[inline]
    fn base_speed(&self, index: u64) -> f64 {
        let offset = match self.mode {
            PitchMode::Orbit => ORBIT_OFFSETS[index as usize % ORBIT_OFFSETS.len()],
            _ => 0.0,
        };
        2.0_f64.powf((self.semitones + offset) / 12.0)
    }
}

pub struct GrainPool {
    grains: [Grain; MAX_GRAINS],
    /// Every active grain sits below this index, so quiet slots cost nothing.
    used: usize,
    samples_until_next: f64,
    rng: Rng,
    spawn_index: u64,
}

impl GrainPool {
    pub fn new() -> Self {
        Self {
            grains: [Grain::inactive(); MAX_GRAINS],
            used: 0,
            samples_until_next: 0.0,
            rng: Rng::new(0xC0FFEE),
            spawn_index: 0,
        }
    }

    pub fn reset(&mut self) {
        self.grains = [Grain::inactive(); MAX_GRAINS];
        self.used = 0;
        self.samples_until_next = 0.0;
        self.spawn_index = 0;
    }

    fn spawn(&mut self, params: &GrainParams) {
        let Some(index) = self.grains.iter().position(|g| !g.active) else {
            return;
        };

        // Apply pitch jitter first so start_delay tracks the actual speed
        // used by this grain — keeps the overlap grid aligned.
        let cents = self.rng.next_bipolar() * params.pitch_jitter_cents;
        let speed_mult = 2.0_f64.powf(cents as f64 / 1200.0);
        let ratio = params.base_speed(self.spawn_index) * speed_mult;
        // Classic keeps both the original read increment and start position.
        let speed = if params.mode == PitchMode::Classic {
            ratio + 1.0
        } else {
            ratio
        };
        let base_delay = ratio * params.size_samples;

        // Phase-offset overlapping grains so they don't read the same buffer
        // position in lockstep. The offset cycles within one grain size:
        // (spawn_index mod overlap_count) * period. This keeps the offset
        // bounded and independent of how long the pool has been running,
        // so changing Size or Density doesn't snowball into a big jump.
        let (overlap_count, period) = Self::spawn_period_info(params);
        let slot_idx = (self.spawn_index % overlap_count as u64) as f64;
        let phase_offset = period * slot_idx;
        self.spawn_index = self.spawn_index.wrapping_add(1);

        // Symmetric position jitter, clamped so the grain never starts
        // closer than size_samples + 2 from the write head (need 2 samples
        // lookahead for cubic interp).
        let jitter_range = params.position_jitter as f64 * params.size_samples;
        let jitter = self.rng.next_bipolar() as f64 * jitter_range;
        let min_delay = match params.mode {
            PitchMode::Classic => params.size_samples + 2.0,
            _ => params.size_samples * (speed - 1.0).max(1.0) + 2.0,
        };
        let start_delay = (base_delay + phase_offset + jitter).max(min_delay);

        // Coherent-sum normalization: overlapping grains read correlated
        // samples, so amplitude adds linearly (1/N), not as 1/√N.
        let gain = (1.0 / overlap_count) as f32;

        self.used = self.used.max(index + 1);
        self.grains[index] = Grain::new(
            start_delay,
            params.size_samples,
            speed,
            params.envelope,
            gain,
        );
    }

    /// Spawn period driven directly by the user's Density parameter.
    /// Returns (overlap_count, period_in_samples).
    ///
    /// `period` = SR / density_hz — honors what the user asks for, so low
    /// density yields audible gaps between grains.
    ///
    /// `overlap_count` = size_samples / period. May be fractional and may
    /// be < 1.0 (sparse grains with silence between them). Used only for
    /// amplitude normalization.
    #[inline]
    fn spawn_period_info(params: &GrainParams) -> (f64, f64) {
        let sr = params.sample_rate as f64;
        let period = (sr / params.density_hz.max(0.01) as f64).max(1.0);
        let overlap_count = (params.size_samples / period).max(1.0);
        (overlap_count, period)
    }

    #[inline]
    fn spawn_period(params: &GrainParams) -> f64 {
        Self::spawn_period_info(params).1
    }

    /// Positions (0..1) of the grains sounding right now.
    pub fn phases(&self) -> impl Iterator<Item = f32> {
        self.grains[..self.used]
            .iter()
            .filter(|g| g.active)
            .map(|g| g.phase as f32)
    }

    /// Process one sample: advance scheduler and mix active grains.
    #[inline]
    pub fn process_sample(&mut self, params: &GrainParams, buffer: &RingBuffer) -> (f32, f32) {
        if self.samples_until_next <= 0.0 {
            self.spawn(params);
            self.samples_until_next += Self::spawn_period(params);
        }
        self.samples_until_next -= 1.0;

        let mut out = (0.0, 0.0);
        for g in &mut self.grains[..self.used] {
            let (left, right) = g.tick(buffer);
            out.0 += left;
            out.1 += right;
        }
        while self.used > 0 && !self.grains[self.used - 1].active {
            self.used -= 1;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_modes_and_reset() {
        let mut pool = GrainPool::new();
        let mut params = GrainParams {
            mode: PitchMode::Classic,
            size_samples: 4800.0,
            semitones: 12.0,
            density_hz: 20.0,
            envelope: EnvelopeShape::default(),
            position_jitter: 0.0,
            pitch_jitter_cents: 0.0,
            sample_rate: 48000.0,
        };
        pool.spawn(&params);
        assert_eq!(pool.grains[0].speed, 3.0);
        params.mode = PitchMode::Tuned;
        pool.spawn(&params);
        assert_eq!(pool.grains[1].speed, 2.0);
        params.mode = PitchMode::Orbit;
        for _ in 0..2 {
            pool.reset();
            for (i, ratio) in [2.0, 1.498307077, 1.0, 1.498307077, 2.0]
                .into_iter()
                .enumerate()
            {
                pool.spawn(&params);
                assert!((pool.grains[i].speed - ratio).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn changing_mode_keeps_active_grains() {
        let mut pool = GrainPool::new();
        let mut params = GrainParams {
            mode: PitchMode::Tuned,
            size_samples: 4800.0,
            semitones: 12.0,
            density_hz: 20.0,
            envelope: EnvelopeShape::default(),
            position_jitter: 0.2,
            pitch_jitter_cents: 25.0,
            sample_rate: 48000.0,
        };
        pool.spawn(&params);
        let original_speed = pool.grains[0].speed;
        params.mode = PitchMode::Orbit;
        pool.spawn(&params);
        assert_eq!(pool.grains[0].speed, original_speed);
        assert_eq!(pool.spawn_index, 2);
    }

    #[test]
    fn finished_grains_free_their_slots() {
        let mut pool = GrainPool::new();
        let buffer = RingBuffer::with_min_capacity(65536);
        let mut params = GrainParams {
            mode: PitchMode::Tuned,
            size_samples: 4800.0,
            semitones: 0.0,
            density_hz: 100.0,
            envelope: EnvelopeShape::default(),
            position_jitter: 0.0,
            pitch_jitter_cents: 0.0,
            sample_rate: 48000.0,
        };
        for _ in 0..20_000 {
            pool.process_sample(&params, &buffer);
            assert!(pool.used <= 11);
            assert!(pool.phases().all(|phase| (0.0..=1.0).contains(&phase)));
        }
        params.density_hz = 1.0;
        for _ in 0..10_000 {
            pool.process_sample(&params, &buffer);
        }
        assert!(pool.used <= 1);
    }
}
