use std::f32::consts::TAU;

use super::delay_line::{DelayBank, Taps};
use super::filters::one_pole_coeff;

const N: usize = 16;

// Mutually prime delay lengths (~15..89 ms). Scaled proportionally at other sample rates.
const BASE_DELAYS_MS: [f32; N] = [
    15.1, 18.7, 22.3, 27.4, 31.9, 36.1, 39.7, 43.3, 47.9, 53.1, 58.7, 63.2, 68.5, 74.1, 80.3, 86.9,
];

/// Tail Time at which the lines run at their base lengths.
pub const REFERENCE_TIME_MS: f32 = 480.0;
pub const MAX_TIME_MS: f32 = 6000.0;
pub const MAX_MODULATION_MS: f32 = 10.0;

/// Feedback is taken literally up to here; the rest of the knob approaches MAX_FEEDBACK.
const LINEAR_FEEDBACK: f32 = 0.95;
const MAX_FEEDBACK: f32 = 0.985;
const FEEDBACK_KNOB_MAX: f32 = 1.1;

/// The LFOs are evaluated once per this many samples and ramped in between.
const LFO_INTERVAL: usize = 128;
/// Slow enough that 10 ms of travel stays a chorus rather than a vibrato.
const LFO_MIN_HZ: f32 = 0.09;
const LFO_MAX_HZ: f32 = 0.31;

#[derive(Clone, PartialEq)]
pub struct FdnParams {
    pub time_ms: f32,
    pub feedback: f32,
    /// 0..1 — controls LP cutoff inside each delay line (0=bright, 1=dark).
    pub damping: f32,
    /// Peak travel of the delay line modulation.
    pub modulation_ms: f32,
}

/// Loop gain of one pass through the network. Always below 1, so the tail always dies out.
pub fn loop_gain(feedback: f32) -> f32 {
    let feedback = feedback.clamp(0.0, FEEDBACK_KNOB_MAX);
    if feedback <= LINEAR_FEEDBACK {
        feedback
    } else {
        let t = (feedback - LINEAR_FEEDBACK) / (FEEDBACK_KNOB_MAX - LINEAR_FEEDBACK);
        LINEAR_FEEDBACK + t * (MAX_FEEDBACK - LINEAR_FEEDBACK)
    }
}

/// Seconds the undamped network needs to fall by 60 dB.
pub fn decay_seconds(time_ms: f32, feedback: f32) -> f32 {
    let mean_ms = BASE_DELAYS_MS.iter().sum::<f32>() / N as f32 * time_ms / REFERENCE_TIME_MS;
    let gain = loop_gain(feedback).max(1e-3);
    mean_ms * 0.001 * -3.0 / gain.log10()
}

pub struct Fdn {
    delays: DelayBank<N>,
    sample_rate: f32,
    base: [f32; N],
    depth: [f32; N],
    feedback: f32,
    damp: f32,
    lp: [f32; N],

    lfo_phase: [f32; N],
    lfo: [f32; N],
    lfo_step: [f32; N],
    lfo_left: usize,
}

impl Fdn {
    pub fn new(sample_rate: f32) -> Self {
        let max_ms = BASE_DELAYS_MS[N - 1] * MAX_TIME_MS / REFERENCE_TIME_MS + MAX_MODULATION_MS;
        Self {
            delays: DelayBank::new((max_ms * 0.001 * sample_rate).ceil() as usize),
            sample_rate,
            base: [1.0; N],
            depth: [0.0; N],
            feedback: 0.0,
            damp: 1.0,
            lp: [0.0; N],
            lfo_phase: initial_phases(),
            lfo: [0.0; N],
            lfo_step: [0.0; N],
            lfo_left: 0,
        }
    }

    pub fn reset(&mut self) {
        self.delays.clear();
        self.lp = [0.0; N];
        self.lfo_phase = initial_phases();
        self.lfo = self.lfo_phase.map(|phase| (phase * TAU).sin());
        self.lfo_step = [0.0; N];
        self.lfo_left = 0;
    }

    pub fn configure(&mut self, p: &FdnParams) {
        let samples_per_ms = 0.001 * self.sample_rate;
        let time_scale = p.time_ms / REFERENCE_TIME_MS;
        self.base = BASE_DELAYS_MS.map(|ms| (ms * samples_per_ms * time_scale).max(2.0));
        // A short line cannot travel far without an audible pitch swing or running dry.
        let travel = p.modulation_ms * samples_per_ms;
        self.depth = self.base.map(|base| travel.min(base * 0.25));
        self.feedback = loop_gain(p.feedback);
        // LP cutoff: damping=0 → 18 kHz (bright), damping=1 → 800 Hz (dark).
        self.damp = one_pole_coeff(18_000.0 * (1.0 - p.damping * 0.956), self.sample_rate);
    }

    /// Process one stereo sample pair.
    /// L output = sum of even lines, R output = sum of odd lines.
    #[inline]
    pub fn process(&mut self, input_l: f32, input_r: f32) -> (f32, f32) {
        if self.lfo_left == 0 {
            self.advance_lfos();
        }
        self.lfo_left -= 1;

        for (lfo, step) in self.lfo.iter_mut().zip(self.lfo_step) {
            *lfo += step;
        }
        let taps = Taps::<N>::new(std::array::from_fn(|i| {
            self.base[i] + self.depth[i] * self.lfo[i]
        }));
        let mut v: [f32; N] = std::array::from_fn(|i| self.delays.read_tap(i, &taps, i));

        // Fast Hadamard Transform 16×16 — only additions, no multiplications.
        // Normalised by 1/sqrt(16), folded into the feedback gain below.
        fht16(&mut v);
        let gain = self.feedback * 0.25;

        // Tonal absorption, feedback gain and stereo input: even lines get L, odd lines get R.
        let input = [input_l, input_r];
        for i in 0..N {
            self.lp[i] += self.damp * (v[i] - self.lp[i]);
            v[i] = self.lp[i] * gain + input[i % 2];
        }
        self.delays.write(v);

        let scale = 1.0 / (N / 2) as f32;
        let out_l = v[0] + v[2] + v[4] + v[6] + v[8] + v[10] + v[12] + v[14];
        let out_r = v[1] + v[3] + v[5] + v[7] + v[9] + v[11] + v[13] + v[15];
        (out_l * scale, out_r * scale)
    }

    fn advance_lfos(&mut self) {
        self.lfo_left = LFO_INTERVAL;
        let cycles = LFO_INTERVAL as f32 / self.sample_rate;
        for i in 0..N {
            // Neighbouring lines get unrelated rates, so the sweeps never line up.
            let spread = (i * 7 % N) as f32 / (N - 1) as f32;
            let hz = LFO_MIN_HZ + (LFO_MAX_HZ - LFO_MIN_HZ) * spread;
            self.lfo_phase[i] = (self.lfo_phase[i] + hz * cycles).fract();
            let target = (self.lfo_phase[i] * TAU).sin();
            self.lfo_step[i] = (target - self.lfo[i]) / LFO_INTERVAL as f32;
        }
    }
}

/// Golden-ratio spacing keeps the starting phases evenly spread.
fn initial_phases() -> [f32; N] {
    std::array::from_fn(|i| (i as f32 * 0.618_034).fract())
}

/// In-place Fast Hadamard Transform for N=16, 4 butterfly stages.
#[inline]
fn fht16(v: &mut [f32; 16]) {
    // Stage 1: stride 1
    for i in (0..16).step_by(2) {
        let a = v[i];
        let b = v[i + 1];
        v[i] = a + b;
        v[i + 1] = a - b;
    }
    // Stage 2: stride 2
    for i in (0..16).step_by(4) {
        let a0 = v[i];
        let a1 = v[i + 1];
        let b0 = v[i + 2];
        let b1 = v[i + 3];
        v[i] = a0 + b0;
        v[i + 1] = a1 + b1;
        v[i + 2] = a0 - b0;
        v[i + 3] = a1 - b1;
    }
    // Stage 3: stride 4
    for i in (0..16).step_by(8) {
        let a0 = v[i];
        let a1 = v[i + 1];
        let a2 = v[i + 2];
        let a3 = v[i + 3];
        let b0 = v[i + 4];
        let b1 = v[i + 5];
        let b2 = v[i + 6];
        let b3 = v[i + 7];
        v[i] = a0 + b0;
        v[i + 1] = a1 + b1;
        v[i + 2] = a2 + b2;
        v[i + 3] = a3 + b3;
        v[i + 4] = a0 - b0;
        v[i + 5] = a1 - b1;
        v[i + 6] = a2 - b2;
        v[i + 7] = a3 - b3;
    }
    // Stage 4: stride 8
    let a0 = v[0];
    let a1 = v[1];
    let a2 = v[2];
    let a3 = v[3];
    let a4 = v[4];
    let a5 = v[5];
    let a6 = v[6];
    let a7 = v[7];
    let b0 = v[8];
    let b1 = v[9];
    let b2 = v[10];
    let b3 = v[11];
    let b4 = v[12];
    let b5 = v[13];
    let b6 = v[14];
    let b7 = v[15];
    v[0] = a0 + b0;
    v[1] = a1 + b1;
    v[2] = a2 + b2;
    v[3] = a3 + b3;
    v[4] = a4 + b4;
    v[5] = a5 + b5;
    v[6] = a6 + b6;
    v[7] = a7 + b7;
    v[8] = a0 - b0;
    v[9] = a1 - b1;
    v[10] = a2 - b2;
    v[11] = a3 - b3;
    v[12] = a4 - b4;
    v[13] = a5 - b5;
    v[14] = a6 - b6;
    v[15] = a7 - b7;
}

#[cfg(test)]
mod tests {
    use super::super::filters::OnePoleLP;
    use super::*;

    const SAMPLE_RATE: f32 = 48_000.0;

    fn params() -> FdnParams {
        FdnParams {
            time_ms: 480.0,
            feedback: 0.7,
            damping: 0.0,
            modulation_ms: 0.0,
        }
    }

    /// Impulse response energy per second-long slice.
    fn impulse_energy(p: &FdnParams, seconds: usize) -> Vec<f64> {
        let mut fdn = Fdn::new(SAMPLE_RATE);
        fdn.reset();
        fdn.configure(p);
        let mut input = 1.0;
        (0..seconds)
            .map(|_| {
                (0..SAMPLE_RATE as usize)
                    .map(|_| {
                        let (l, r) = fdn.process(input, input);
                        input = 0.0;
                        (l * l + r * r) as f64
                    })
                    .sum()
            })
            .collect()
    }

    #[test]
    fn transform_is_orthogonal() {
        for i in 0..N {
            let mut v = [0.0; N];
            v[i] = 1.0;
            fht16(&mut v);
            assert!(v.iter().all(|x| x.abs() == 1.0));
            fht16(&mut v);
            assert!((0..N).all(|j| v[j] == if i == j { N as f32 } else { 0.0 }));
        }
    }

    #[test]
    fn tail_decays_at_every_extreme() {
        for modulation_ms in [0.0, MAX_MODULATION_MS] {
            for time_ms in [50.0, MAX_TIME_MS] {
                let p = FdnParams {
                    time_ms,
                    feedback: FEEDBACK_KNOB_MAX,
                    modulation_ms,
                    ..params()
                };
                let energy = impulse_energy(&p, 10);
                assert!(energy.iter().all(|e| e.is_finite()));
                assert!(
                    energy[9] < energy[3],
                    "{time_ms} {modulation_ms}: {energy:?}"
                );
            }
        }
    }

    #[test]
    fn decay_estimate_matches_the_network() {
        let p = params();
        let seconds = decay_seconds(p.time_ms, p.feedback);
        let mut fdn = Fdn::new(SAMPLE_RATE);
        fdn.reset();
        fdn.configure(&p);
        // Listen below 1 kHz, where the damping inside the loop does not shorten the tail.
        let mut low = [OnePoleLP::new(), OnePoleLP::new()];
        for filter in &mut low {
            filter.set_cutoff(1_000.0, SAMPLE_RATE);
        }
        let response: Vec<f64> = (0..(seconds * 1.5 * SAMPLE_RATE) as usize)
            .map(|i| fdn.process(if i == 0 { 1.0 } else { 0.0 }, 0.0).0)
            .map(|x| low.iter_mut().fold(x, |x, filter| filter.process(x)))
            .map(|x| (x * x) as f64)
            .collect();
        // Schroeder integral: fit the slope between -5 and -35 dB.
        let total: f64 = response.iter().sum();
        let mut left = total;
        let mut at = [None; 2];
        for (i, e) in response.iter().enumerate() {
            left -= e;
            for (slot, level) in at.iter_mut().zip([-0.5, -3.5]) {
                if slot.is_none() && left <= total * 10f64.powf(level) {
                    *slot = Some(i as f32 / SAMPLE_RATE);
                }
            }
        }
        let measured = (at[1].unwrap() - at[0].unwrap()) * 2.0;
        assert!(
            (measured / seconds - 1.0).abs() < 0.2,
            "{measured} vs {seconds}"
        );
    }

    #[test]
    fn modulation_changes_the_tail() {
        let render = |modulation_ms| {
            let mut fdn = Fdn::new(SAMPLE_RATE);
            fdn.reset();
            fdn.configure(&FdnParams {
                modulation_ms,
                ..params()
            });
            (0..48_000)
                .map(|i| fdn.process((i as f32 * 0.05).sin(), 0.0).0)
                .collect::<Vec<_>>()
        };
        let still = render(0.0);
        let moving = render(4.0);
        let difference: f32 = still.iter().zip(&moving).map(|(a, b)| (a - b).abs()).sum();
        assert!(difference / 48_000.0 > 1e-3);
    }

    #[test]
    fn upper_feedback_range_keeps_lengthening_the_tail() {
        assert_eq!(loop_gain(0.6), 0.6);
        assert!(loop_gain(1.0) > loop_gain(0.95));
        assert!(loop_gain(1.1) > loop_gain(1.0));
        assert!(loop_gain(2.0) < 1.0);
    }
}
