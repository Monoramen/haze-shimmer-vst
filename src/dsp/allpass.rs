use super::delay_line::DelayBank;

/// Schroeder allpass: y = -g*x + z, where z = delayed(x + g*y)
pub struct Allpass {
    line: DelayBank<1>,
    delay_samples: usize,
    gain: f32,
}

impl Allpass {
    pub fn new(delay_samples: usize, gain: f32) -> Self {
        let delay_samples = delay_samples.max(1);
        Self {
            line: DelayBank::new(delay_samples),
            delay_samples,
            gain,
        }
    }

    pub fn reset(&mut self) {
        self.line.clear();
    }

    pub fn set_gain(&mut self, gain: f32) {
        self.gain = gain.clamp(-0.95, 0.95);
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let delayed = self.line.read_whole(0, self.delay_samples);
        let v = x + delayed * self.gain;
        self.line.write([v]);
        delayed - v * self.gain
    }
}

/// Four cascaded allpasses that smear transients before they enter the late tail.
pub struct DiffusionChain {
    stages: [Allpass; 4],
}

impl DiffusionChain {
    pub fn new(lengths_ms: [f32; 4], sample_rate: f32) -> Self {
        Self {
            stages: lengths_ms
                .map(|ms| Allpass::new((ms * 0.001 * sample_rate).round() as usize, 0.0)),
        }
    }

    pub fn reset(&mut self) {
        for s in &mut self.stages {
            s.reset();
        }
    }

    /// amount in [0, 1]: 0 is a plain delay, 1 is full diffusion (gain 0.7).
    pub fn configure(&mut self, amount: f32) {
        for s in &mut self.stages {
            s.set_gain(0.7 * amount.clamp(0.0, 1.0));
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.stages.iter_mut().fold(x, |y, stage| stage.process(y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diffusion_preserves_energy_and_spreads_the_impulse() {
        let mut chain = DiffusionChain::new([2.3, 3.7, 5.9, 9.1], 48_000.0);
        chain.configure(0.8);
        let response: Vec<f32> = (0..48_000)
            .map(|i| chain.process(if i == 0 { 1.0 } else { 0.0 }))
            .collect();
        let energy: f32 = response.iter().map(|x| x * x).sum();
        let peak = response.iter().fold(0.0f32, |p, x| p.max(x.abs()));
        assert!((energy - 1.0).abs() < 1e-3, "{energy}");
        assert!(peak < 0.5, "{peak}");
    }
}
