use super::delay_line::DelayBank;
use super::filters::{OnePoleHP, OnePoleLP, soft_clip};

pub const MODE_PING_PONG: i32 = 1;
pub const MODE_MID_SIDE: i32 = 2;

#[derive(Clone, PartialEq)]
pub struct GrainDelayParams {
    pub time_ms: f32,
    pub feedback: f32,
    /// 0 = stereo, otherwise MODE_PING_PONG or MODE_MID_SIDE.
    pub mode: i32,
    pub mix: f32,
    pub pan: f32,
    pub detune_cents: f32,
    pub hpf_hz: f32,
    pub lpf_hz: f32,
    pub duck: f32,
}

/// Follows the delay time. Small moves glide like tape; a jump (another division, SYNC
/// toggled) crossfades between the old and the new read position instead of clicking.
struct DelayTime {
    from_ms: f32,
    to_ms: f32,
    /// 1 = settled on `to_ms`.
    fade: f32,
    fade_step: f32,
    glide: f32,
}

impl DelayTime {
    /// Smoothed knob moves stay well below this distance per sample.
    const JUMP_MS: f32 = 2.0;
    const FADE_SECONDS: f32 = 0.03;
    const GLIDE_SECONDS: f32 = 0.005;

    fn new(sample_rate: f32) -> Self {
        Self {
            from_ms: 0.0,
            to_ms: 0.0,
            fade: 1.0,
            fade_step: 1.0 / (Self::FADE_SECONDS * sample_rate),
            glide: 1.0 - (-1.0 / (Self::GLIDE_SECONDS * sample_rate)).exp(),
        }
    }

    /// The next target is taken over at once.
    fn reset(&mut self) {
        self.to_ms = 0.0;
        self.fade = 1.0;
    }

    #[inline]
    fn follow(&mut self, target_ms: f32) {
        if self.fade < 1.0 {
            self.fade = (self.fade + self.fade_step).min(1.0);
            return;
        }
        let distance = target_ms - self.to_ms;
        if self.to_ms == 0.0 {
            self.to_ms = target_ms;
        } else if distance.abs() > Self::JUMP_MS {
            self.from_ms = self.to_ms;
            self.to_ms = target_ms;
            self.fade = 0.0;
        } else if distance.abs() < 1e-3 {
            self.to_ms = target_ms;
        } else {
            self.to_ms += distance * self.glide;
        }
    }

    #[inline]
    fn read(&self, lines: &DelayBank<2>, line: usize, samples_per_ms: f32) -> f32 {
        let new = lines.read(line, self.to_ms * samples_per_ms);
        if self.fade >= 1.0 {
            return new;
        }
        let old = lines.read(line, self.from_ms * samples_per_ms);
        old + (new - old) * self.fade
    }
}

pub struct GrainDelay {
    sample_rate: f32,
    params: Option<GrainDelayParams>,
    /// Left and right, or mid and side.
    lines: DelayBank<2>,
    time: DelayTime,
    /// Delay time of the second line relative to the first.
    ratio_r: f32,
    fb_l: f32,
    fb_r: f32,
    hpf_l: OnePoleHP,
    hpf_r: OnePoleHP,
    lpf_l: OnePoleLP,
    lpf_r: OnePoleLP,
    /// Smoothed duck envelope follower.
    duck_env: f32,
    duck_attack: f32,
    duck_release: f32,
}

impl GrainDelay {
    const DUCK_ATTACK_SECONDS: f32 = 0.07;
    const DUCK_RELEASE_SECONDS: f32 = 0.21;

    pub fn new(sample_rate: f32) -> Self {
        // DETUNE only ever shortens the right line, so this covers both.
        let max_samples = (crate::MAX_SYNC_DELAY_MS * 0.001 * sample_rate).ceil() as usize;
        Self {
            sample_rate,
            params: None,
            lines: DelayBank::new(max_samples),
            time: DelayTime::new(sample_rate),
            ratio_r: 1.0,
            fb_l: 0.0,
            fb_r: 0.0,
            hpf_l: OnePoleHP::new(),
            hpf_r: OnePoleHP::new(),
            lpf_l: OnePoleLP::new(),
            lpf_r: OnePoleLP::new(),
            duck_env: 0.0,
            duck_attack: 1.0 - (-1.0 / (Self::DUCK_ATTACK_SECONDS * sample_rate)).exp(),
            duck_release: 1.0 - (-1.0 / (Self::DUCK_RELEASE_SECONDS * sample_rate)).exp(),
        }
    }

    pub fn reset(&mut self) {
        self.lines.clear();
        self.time.reset();
        self.fb_l = 0.0;
        self.fb_r = 0.0;
        self.hpf_l.reset();
        self.hpf_r.reset();
        self.lpf_l.reset();
        self.lpf_r.reset();
        self.duck_env = 0.0;
    }

    /// Coefficients are only recomputed when something moved.
    #[inline]
    fn configure(&mut self, p: &GrainDelayParams) {
        if self.params.as_ref() == Some(p) {
            return;
        }
        self.hpf_l.set_cutoff(p.hpf_hz, self.sample_rate);
        self.hpf_r.set_cutoff(p.hpf_hz, self.sample_rate);
        self.lpf_l.set_cutoff(p.lpf_hz, self.sample_rate);
        self.lpf_r.set_cutoff(p.lpf_hz, self.sample_rate);
        self.ratio_r = if p.mode == MODE_MID_SIDE {
            0.75
        } else {
            // Pitch up = shorter delay.
            2.0_f32.powf(-p.detune_cents / 1200.0)
        };
        self.params = Some(p.clone());
    }

    #[inline]
    pub fn process(&mut self, in_l: f32, in_r: f32, p: &GrainDelayParams) -> (f32, f32) {
        self.configure(p);

        // In Mid/Side the lines carry mid and side instead of left and right.
        let mid_side = p.mode == MODE_MID_SIDE;
        let (line_in_l, line_in_r) = if mid_side {
            ((in_l + in_r) * 0.5, (in_l - in_r) * 0.5)
        } else {
            (in_l, in_r)
        };
        let (out_l, out_r) = self.recirculate(line_in_l, line_in_r, p);
        let (raw_l, raw_r) = if mid_side {
            (out_l + out_r, out_l - out_r)
        } else {
            (out_l, out_r)
        };

        // Tone shaping on delay output.
        let filt_l = self.hpf_l.process(self.lpf_l.process(raw_l));
        let filt_r = self.hpf_r.process(self.lpf_r.process(raw_r));

        // Duck: envelope follower on input suppresses delay output.
        let rise = in_l.abs().max(in_r.abs()) - self.duck_env;
        self.duck_env += rise
            * if rise > 0.0 {
                self.duck_attack
            } else {
                self.duck_release
            };
        let duck_gain = 1.0 - p.duck * self.duck_env.min(1.0);

        let wet_l = filt_l * duck_gain * (1.0 - p.pan.max(0.0));
        let wet_r = filt_r * duck_gain * (1.0 + p.pan.min(0.0));

        // Mix dry/wet.
        let out_l = in_l * (1.0 - p.mix) + wet_l * p.mix;
        let out_r = in_r * (1.0 - p.mix) + wet_r * p.mix;
        (out_l, out_r)
    }

    #[inline]
    fn recirculate(&mut self, in_l: f32, in_r: f32, p: &GrainDelayParams) -> (f32, f32) {
        self.lines
            .write([soft_clip(in_l + self.fb_l), soft_clip(in_r + self.fb_r)]);

        self.time.follow(p.time_ms);
        let samples_per_ms = 0.001 * self.sample_rate;
        let out_l = self.time.read(&self.lines, 0, samples_per_ms);
        let out_r = self
            .time
            .read(&self.lines, 1, samples_per_ms * self.ratio_r);

        let (fb_l, fb_r) = if p.mode == MODE_PING_PONG {
            (out_r, out_l)
        } else {
            (out_l, out_r)
        };
        self.fb_l = fb_l * p.feedback;
        self.fb_r = fb_r * p.feedback;
        (out_l, out_r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> GrainDelayParams {
        GrainDelayParams {
            time_ms: 10.0,
            feedback: 0.0,
            mode: 0,
            mix: 1.0,
            pan: 0.0,
            detune_cents: 0.0,
            hpf_hz: 20.0,
            lpf_hz: 400.0,
            duck: 0.0,
        }
    }

    #[test]
    fn pan_changes_only_delayed_signal() {
        for pan in [-1.0, 0.0, 1.0] {
            let mut delay = GrainDelay::new(1_000.0);
            let mut p = GrainDelayParams { pan, ..params() };
            let mut output = (0.0, 0.0);
            for i in 0..10 {
                let input = if i == 0 { 0.5 } else { 0.0 };
                output = delay.process(input, input, &p);
            }
            assert!(output.0.abs() > 0.0 || output.1.abs() > 0.0);
            if pan == -1.0 {
                assert_eq!(output.1, 0.0);
            }
            if pan == 0.0 {
                assert_eq!(output.0, output.1);
            }
            if pan == 1.0 {
                assert_eq!(output.0, 0.0);
            }
            p.mix = 0.0;
            assert_eq!(delay.process(0.25, 0.5, &p), (0.25, 0.5));
        }
    }

    #[test]
    fn synchronized_delay_fits_and_tracks_sample_rate() {
        for sample_rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let mut delay = GrainDelay::new(sample_rate);
            let p = GrainDelayParams {
                time_ms: crate::division_to_ms(4, 120.0),
                ..params()
            };
            let samples = (p.time_ms * 0.001 * sample_rate).round() as usize;
            for index in 0..samples {
                let input = if index == 0 { 0.5 } else { 0.0 };
                let (left, _) = delay.recirculate(input, 0.0, &p);
                assert_eq!(left.abs() > 0.01, index == samples - 1);
            }
        }
    }

    #[test]
    fn modes_route_the_repeats() {
        // An impulse on the left only; returns what each channel holds at repeat 1 and 2.
        let repeats = |mode| {
            let mut delay = GrainDelay::new(1_000.0);
            let p = GrainDelayParams {
                feedback: 0.5,
                mode,
                lpf_hz: 20_000.0,
                ..params()
            };
            let out: Vec<_> = (0..40)
                .map(|i| delay.process(if i == 0 { 0.5 } else { 0.0 }, 0.0, &p))
                .map(|(l, r)| (l.abs() > 0.05, r.abs() > 0.05))
                .collect();
            [out[9], out[19]]
        };
        assert_eq!(repeats(0), [(true, false), (true, false)]);
        assert_eq!(repeats(MODE_PING_PONG), [(true, false), (false, true)]);
        // The side line runs at 3/4 time, so the mid repeat reaches both channels.
        assert_eq!(repeats(MODE_MID_SIDE)[0], (true, true));
    }

    #[test]
    fn jumping_to_another_time_does_not_click() {
        let sample_rate = 48_000.0;
        let mut delay = GrainDelay::new(sample_rate);
        let mut p = GrainDelayParams {
            time_ms: 500.0,
            lpf_hz: 20_000.0,
            ..params()
        };
        let mut previous = 0.0;
        let mut steepest = [0.0f32; 2];
        for i in 0..96_000 {
            if i == 60_000 {
                p.time_ms = 333.0;
            }
            let input = (std::f32::consts::TAU * 200.0 * i as f32 / sample_rate).sin() * 0.5;
            let (left, _) = delay.process(input, input, &p);
            if i > 48_000 {
                let step = &mut steepest[usize::from(i >= 60_000)];
                *step = step.max((left - previous).abs());
            }
            previous = left;
        }
        assert!(steepest[1] < steepest[0] * 1.5, "{steepest:?}");
    }
}
