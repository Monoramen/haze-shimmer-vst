use super::allpass::{Allpass, DiffusionChain};
use super::early_reflections::EarlyReflections;
use super::fdn::{Fdn, FdnParams, REFERENCE_TIME_MS};
use super::filters::{OnePoleHP, OnePoleLP};

#[derive(Clone, PartialEq)]
pub struct ReverbParams {
    pub time_ms: f32,
    pub feedback: f32,
    /// Smears the tail input and darkens the recirculation.
    pub diffusion: f32,
    pub modulation_ms: f32,
    pub hpf_hz: f32,
    pub lpf_hz: f32,
}

// Slightly different per channel, so a mono input still opens up into stereo.
const DIFFUSION_L_MS: [f32; 4] = [2.3, 3.7, 5.9, 9.1];
const DIFFUSION_R_MS: [f32; 4] = [2.9, 3.3, 6.7, 8.3];

pub struct Reverb {
    sample_rate: f32,
    params: Option<ReverbParams>,
    fdn: Fdn,
    early: EarlyReflections,
    /// Allpass decorrelator on the R channel input (~0.5 ms).
    decorr_r: Allpass,
    diffusion_l: DiffusionChain,
    diffusion_r: DiffusionChain,
    hpf_l: OnePoleHP,
    hpf_r: OnePoleHP,
    lpf_l: OnePoleLP,
    lpf_r: OnePoleLP,
}

impl Reverb {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            params: None,
            fdn: Fdn::new(sample_rate),
            early: EarlyReflections::new(sample_rate),
            decorr_r: Allpass::new((0.5e-3 * sample_rate).ceil() as usize, 0.5),
            diffusion_l: DiffusionChain::new(DIFFUSION_L_MS, sample_rate),
            diffusion_r: DiffusionChain::new(DIFFUSION_R_MS, sample_rate),
            hpf_l: OnePoleHP::new(),
            hpf_r: OnePoleHP::new(),
            lpf_l: OnePoleLP::new(),
            lpf_r: OnePoleLP::new(),
        }
    }

    pub fn reset(&mut self) {
        self.fdn.reset();
        self.early.reset();
        self.decorr_r.reset();
        self.diffusion_l.reset();
        self.diffusion_r.reset();
        self.hpf_l.reset();
        self.hpf_r.reset();
        self.lpf_l.reset();
        self.lpf_r.reset();
    }

    /// Cheap to call per sample: coefficients are only recomputed when something moved.
    #[inline]
    pub fn configure(&mut self, p: &ReverbParams) {
        if self.params.as_ref() == Some(p) {
            return;
        }
        self.fdn.configure(&FdnParams {
            time_ms: p.time_ms,
            feedback: p.feedback,
            damping: p.diffusion,
            modulation_ms: p.modulation_ms,
        });
        self.early.configure(p.time_ms / REFERENCE_TIME_MS);
        self.diffusion_l.configure(p.diffusion);
        self.diffusion_r.configure(p.diffusion);
        self.hpf_l.set_cutoff(p.hpf_hz, self.sample_rate);
        self.hpf_r.set_cutoff(p.hpf_hz, self.sample_rate);
        self.lpf_l.set_cutoff(p.lpf_hz, self.sample_rate);
        self.lpf_r.set_cutoff(p.lpf_hz, self.sample_rate);
        self.params = Some(p.clone());
    }

    /// Returns (tail_l, tail_r, early_l, early_r).
    #[inline]
    pub fn process(&mut self, input_l: f32, input_r: f32) -> (f32, f32, f32, f32) {
        // Early reflections: true stereo — L and R have independent tap patterns.
        let (early_l, early_r) = self.early.process(input_l, input_r);

        let fdn_l = self.diffusion_l.process(input_l);
        let fdn_r = self.diffusion_r.process(self.decorr_r.process(input_r));
        let (raw_l, raw_r) = self.fdn.process(fdn_l, fdn_r);

        // Tone shaping on FDN output.
        let tail_l = self.hpf_l.process(self.lpf_l.process(raw_l));
        let tail_r = self.hpf_r.process(self.lpf_r.process(raw_r));

        (tail_l, tail_r, early_l, early_r)
    }
}
