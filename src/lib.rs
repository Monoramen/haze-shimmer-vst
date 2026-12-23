use nih_plug::prelude::*;
use std::sync::Arc;

mod dsp;
mod editor;
mod meters;
mod params;

use dsp::envelope::EnvelopeShape;
use dsp::fdn::decay_seconds;
use dsp::filters::{AntiAlias, DcBlocker, soft_clip};
use dsp::grain_delay::{GrainDelay, GrainDelayParams};
use dsp::grain_pool::{GrainParams, GrainPool, PitchMode};
use dsp::reverb::{Reverb, ReverbParams};
use dsp::ring_buffer::RingBuffer;
use dsp::shimmer::{ShimmerMode, SmoothShifter};
use meters::Meters;
use params::ShimmerParams;

// 400 ms * (10.08x max pitch ratio + phase offset + jitter) < 5 s.
const BUFFER_SECONDS: f32 = 5.0;
const MODE_FADE_SECONDS: f32 = 0.05;
const SHIMMER_FADE_SECONDS: f32 = 0.02;
/// Upper bound for the tail length reported to the host.
const MAX_TAIL_SECONDS: f32 = 120.0;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_SYNC_DELAY_MS: f32 = (16.0 * 60_000.0 / MIN_TEMPO_BPM) as f32;

fn history(sample_rate: f32) -> RingBuffer {
    RingBuffer::with_min_capacity((sample_rate * BUFFER_SECONDS) as usize)
}

#[test]
fn history_covers_maximum_grain_delay() {
    for sample_rate in [44_100.0, 48_000.0, 192_000.0, 384_000.0] {
        // Size 400 ms, pitch +36 st, drift +400 ct, one size each for offset and jitter.
        let max_delay = 0.4 * sample_rate * (2f32.powf(40.0 / 12.0) + 2.0);
        let mut history = history(sample_rate);
        let delay = max_delay.ceil() as usize;
        history.write(1.0, -1.0);
        for _ in 0..delay {
            history.write(0.0, 0.0);
        }
        assert_eq!(history.read_cubic(delay as f64), (1.0, -1.0));
    }
}

// Division indices: 0=2/1, 1=3/1, 2=4/1, 3=1/1, 4=1/2, 5=1/2T, 6=1/4, 7=1/4T, 8=1/8, 9=1/8T, 10=1/16, 11=1/16T, 12=1/32, 13=1/32T
const DIVISION_BEATS: [f64; 14] = [
    8.0,        // 2/1
    12.0,       // 3/1
    16.0,       // 4/1
    4.0,        // 1/1
    2.0,        // 1/2
    4.0 / 3.0,  // 1/2T
    1.0,        // 1/4
    2.0 / 3.0,  // 1/4T
    0.5,        // 1/8
    1.0 / 3.0,  // 1/8T
    0.25,       // 1/16
    1.0 / 6.0,  // 1/16T
    0.125,      // 1/32
    1.0 / 12.0, // 1/32T
];

#[inline]
fn division_to_ms(division: i32, tempo_bpm: f64) -> f32 {
    let beats = DIVISION_BEATS[division.clamp(0, 13) as usize];
    let beat_ms = 60_000.0 / tempo_bpm.max(MIN_TEMPO_BPM);
    (beats * beat_ms) as f32
}

#[test]
fn sync_divisions_and_minimum_tempo() {
    assert_eq!(division_to_ms(0, 120.0), 4_000.0);
    assert_eq!(division_to_ms(2, 120.0), 8_000.0);
    assert_eq!(division_to_ms(2, 20.0), MAX_SYNC_DELAY_MS);
    assert_eq!(division_to_ms(2, 10.0), MAX_SYNC_DELAY_MS);
}

/// Delay time of the GRAIN DELAY section, synced or free.
fn delay_time_ms(p: &ShimmerParams, free_ms: f32, tempo_bpm: f64) -> f32 {
    if p.grain_delay_sync.value() {
        division_to_ms(p.grain_delay_division.value(), tempo_bpm)
    } else {
        free_ms
    }
}

/// Rough time until the plugin falls silent after its input stops.
fn tail_seconds(p: &ShimmerParams, tempo_bpm: f64) -> f32 {
    let reverb = decay_seconds(p.tail_time_ms.value(), p.tail_feedback.value());
    if !p.shimmer_enabled.value() {
        return reverb.min(MAX_TAIL_SECONDS);
    }
    let delay = delay_time_ms(p, p.grain_delay_time_ms.value(), tempo_bpm) * 0.001;
    let repeats = 1.0 - 3.0 / p.grain_delay_feedback.value().max(1e-3).log10();
    ((reverb + delay * repeats) / (1.0 - p.regen.value())).min(MAX_TAIL_SECONDS)
}

#[test]
fn tail_length_follows_the_controls() {
    let p = ShimmerParams::default();
    let short = tail_seconds(&p, 120.0);
    assert!((1.0..10.0).contains(&short), "{short}");
}

/// Values derived from the pitch controls, recomputed only when one of them moves.
#[derive(Clone, Copy, PartialEq)]
struct PitchKey {
    semitones: f32,
    drift_cents: f32,
    classic: bool,
}

pub struct ShimmerGranular {
    params: Arc<ShimmerParams>,
    meters: Arc<Meters>,

    sample_rate: f32,

    history: RingBuffer,
    anti_alias: AntiAlias,
    pool: GrainPool,
    smooth_shifter: SmoothShifter,
    /// 0 = Granular, 1 = Smooth.
    smooth_blend: f32,
    pitch_key: Option<PitchKey>,
    pitch_ratio: f64,

    reverb: Reverb,
    grain_delay: GrainDelay,

    dc_l: DcBlocker,
    dc_r: DcBlocker,

    fb_state_l: f32,
    fb_state_r: f32,

    /// Fades the shimmer branch when GRAIN is switched; it sleeps at 0.
    shimmer_level: f32,
    tempo_bpm: f64,

    /// Dry/Wet position the gains below were computed for.
    dry_wet: f32,
    dry_gain: f32,
    wet_gain: f32,
}

impl Default for ShimmerGranular {
    fn default() -> Self {
        let sr = 48_000.0;
        Self {
            params: Arc::new(ShimmerParams::default()),
            meters: Arc::new(Meters::default()),
            sample_rate: sr,
            history: history(sr),
            anti_alias: AntiAlias::new(sr),
            pool: GrainPool::new(),
            smooth_shifter: SmoothShifter::new(),
            smooth_blend: 0.0,
            pitch_key: None,
            pitch_ratio: 1.0,
            reverb: Reverb::new(sr),
            grain_delay: GrainDelay::new(sr),
            dc_l: DcBlocker::new(sr),
            dc_r: DcBlocker::new(sr),
            fb_state_l: 0.0,
            fb_state_r: 0.0,
            shimmer_level: 1.0,
            tempo_bpm: 120.0,
            dry_wet: 0.0,
            dry_gain: 1.0,
            wet_gain: 0.0,
        }
    }
}

impl ShimmerGranular {
    /// Silences the shimmer branch. Constant-time apart from the fixed grain slots.
    fn reset_shimmer(&mut self) {
        self.pool.reset();
        self.smooth_shifter.reset();
        self.grain_delay.reset();
        self.dc_l.reset();
        self.dc_r.reset();
        self.fb_state_l = 0.0;
        self.fb_state_r = 0.0;
    }
}

impl Plugin for ShimmerGranular {
    const NAME: &'static str = "Shimmer Granular";
    const VENDOR: &'static str = "Monoramen";
    const URL: &'static str = "";
    const EMAIL: &'static str = "monoramens@gmail.com";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(2),
        main_output_channels: NonZeroU32::new(2),
        aux_input_ports: &[],
        aux_output_ports: &[],
        names: PortNames::const_default(),
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::None;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::None;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        editor::create(self.params.clone(), self.meters.clone())
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;
        self.history = history(self.sample_rate);
        self.anti_alias = AntiAlias::new(self.sample_rate);
        self.pitch_key = None;
        self.reverb = Reverb::new(self.sample_rate);
        self.grain_delay = GrainDelay::new(self.sample_rate);
        self.dc_l = DcBlocker::new(self.sample_rate);
        self.dc_r = DcBlocker::new(self.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.history.clear();
        self.anti_alias.reset();
        self.reset_shimmer();
        self.reverb.reset();
        self.smooth_blend = if self.params.shimmer_mode.value() == ShimmerMode::Smooth {
            1.0
        } else {
            0.0
        };
        self.shimmer_level = if self.params.shimmer_enabled.value() {
            1.0
        } else {
            0.0
        };
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        if let Some(bpm) = context
            .transport()
            .tempo
            .filter(|bpm| bpm.is_finite() && *bpm > 0.0)
        {
            self.tempo_bpm = bpm;
        }

        let params = self.params.clone();
        let p = &*params;
        let mode_step = 1.0 / (self.sample_rate * MODE_FADE_SECONDS).max(1.0);
        let shimmer_step = 1.0 / (self.sample_rate * SHIMMER_FADE_SECONDS).max(1.0);
        let mut peak = [0.0f32; 2];

        for mut channel_samples in buffer.iter_samples() {
            let mut channels = channel_samples.iter_mut();
            let (Some(left), Some(right)) = (channels.next(), channels.next()) else {
                continue;
            };
            // One bad sample would otherwise circulate in the feedback paths forever.
            let finite = |x: f32| if x.is_finite() { x } else { 0.0 };
            let (in_l, in_r) = (finite(*left), finite(*right));

            let grain_size_ms = p.grain_size_ms.smoothed.next();
            let pitch_shift_st = p.pitch_shift_semitones.smoothed.next();
            let regen = p.regen.smoothed.next();
            let dry_wet = p.dry_wet.smoothed.next();
            let out_gain = p.output_gain.smoothed.next();
            let tone_spread = p.tone_spread.smoothed.next();
            let output_width = p.output_width.smoothed.next();
            let tail_mix = p.tail_mix.smoothed.next();

            let gp = GrainParams {
                mode: p.pitch_mode.value(),
                size_samples: (grain_size_ms * 0.001 * self.sample_rate) as f64,
                semitones: pitch_shift_st as f64,
                density_hz: p.grain_density.smoothed.next(),
                envelope: EnvelopeShape {
                    attack: p.env_attack.value(),
                    hold: p.env_hold.value(),
                    attack_curve: p.env_attack_curve.value(),
                    release_curve: p.env_release_curve.value(),
                },
                position_jitter: p.position_jitter.value(),
                pitch_jitter_cents: p.pitch_jitter.value(),
                sample_rate: self.sample_rate,
            };
            let gd = GrainDelayParams {
                time_ms: delay_time_ms(p, p.grain_delay_time_ms.smoothed.next(), self.tempo_bpm),
                feedback: p.grain_delay_feedback.smoothed.next(),
                mode: p.grain_delay_mode.value(),
                mix: p.gd_mix.smoothed.next(),
                pan: p.gd_pan.smoothed.next(),
                detune_cents: p.gd_detune.smoothed.next(),
                hpf_hz: p.gd_hpf.smoothed.next(),
                lpf_hz: p.gd_lpf.smoothed.next(),
                duck: p.gd_duck.smoothed.next(),
            };
            self.reverb.configure(&ReverbParams {
                time_ms: p.tail_time_ms.smoothed.next(),
                feedback: p.tail_feedback.smoothed.next(),
                diffusion: p.tail_diffusion.smoothed.next(),
                modulation_ms: p.tail_modulation_ms.smoothed.next(),
                hpf_hz: p.tail_hpf.smoothed.next(),
                lpf_hz: p.tail_lpf.smoothed.next(),
            });

            // Grains drift around the set pitch, and Classic reads one sample per sample faster.
            let granular = self.smooth_blend < 1.0;
            let key = PitchKey {
                semitones: pitch_shift_st,
                drift_cents: if granular { gp.pitch_jitter_cents } else { 0.0 },
                classic: granular && gp.mode == PitchMode::Classic,
            };
            if self.pitch_key != Some(key) {
                self.pitch_key = Some(key);
                self.pitch_ratio = 2.0_f64.powf(gp.semitones / 12.0);
                let fastest = self.pitch_ratio as f32 * 2.0_f32.powf(key.drift_cents / 1200.0);
                self.anti_alias
                    .set_speed(fastest + if key.classic { 1.0 } else { 0.0 });
            }

            // Classic shimmer topology: Input → Reverb → Pitch → Feedback → Mix.
            let (raw_tail_l, raw_tail_r, early_l, early_r) = self
                .reverb
                .process(in_l + self.fb_state_l, in_r + self.fb_state_r);

            // Spread: blend between mono mix and full stereo FDN output.
            let tail_mono = (raw_tail_l + raw_tail_r) * 0.5;
            let tail_l = tail_mono + (raw_tail_l - tail_mono) * tone_spread;
            let tail_r = tail_mono + (raw_tail_r - tail_mono) * tone_spread;

            // Buffer the reverb tail for the pitch shifters.
            let (source_l, source_r) = self.anti_alias.process(tail_l, tail_r);
            self.history.write(source_l, source_r);

            let target = if p.shimmer_enabled.value() { 1.0 } else { 0.0 };
            let was_audible = self.shimmer_level > 0.0;
            self.shimmer_level += (target - self.shimmer_level).clamp(-shimmer_step, shimmer_step);

            let (delayed_l, delayed_r) = if self.shimmer_level > 0.0 {
                let target = if p.shimmer_mode.value() == ShimmerMode::Smooth {
                    1.0
                } else {
                    0.0
                };
                self.smooth_blend += (target - self.smooth_blend).clamp(-mode_step, mode_step);

                // Outside a crossfade only one of the two engines runs.
                let blend = self.smooth_blend;
                let (grain_l, grain_r) = if blend < 1.0 {
                    self.pool.process_sample(&gp, &self.history)
                } else {
                    (0.0, 0.0)
                };
                let (smooth_l, smooth_r) = if blend > 0.0 {
                    self.smooth_shifter
                        .process(&self.history, gp.size_samples, self.pitch_ratio)
                } else {
                    (0.0, 0.0)
                };

                let (l, r) = self.grain_delay.process(
                    grain_l + (smooth_l - grain_l) * blend,
                    grain_r + (smooth_r - grain_r) * blend,
                    &gd,
                );
                (l * self.shimmer_level, r * self.shimmer_level)
            } else {
                if was_audible {
                    self.reset_shimmer();
                }
                (0.0, 0.0)
            };

            // Regen: pitched output recirculated back into reverb input.
            if self.shimmer_level > 0.0 {
                self.fb_state_l = soft_clip(self.dc_l.process(delayed_l * regen));
                self.fb_state_r = soft_clip(self.dc_r.process(delayed_r * regen));
            }

            // Wet = early reflections + reverb tail + pitched+delayed shimmer branch.
            // tail_mix=0 → весь вклад в хвост, tail_mix=1 → весь вклад в shimmer.
            let tail_w = 0.70 * (1.0 - tail_mix * self.shimmer_level);
            let shimmer_w = 0.70 * tail_mix;
            let wet_l = early_l * 0.30 + tail_l * tail_w + delayed_l * shimmer_w;
            let wet_r = early_r * 0.30 + tail_r * tail_w + delayed_r * shimmer_w;

            // Equal-power dry/wet crossfade.
            if dry_wet != self.dry_wet {
                self.dry_wet = dry_wet;
                (self.wet_gain, self.dry_gain) = (dry_wet * std::f32::consts::FRAC_PI_2).sin_cos();
            }
            let mixed_l = in_l * self.dry_gain + wet_l * self.wet_gain;
            let mixed_r = in_r * self.dry_gain + wet_r * self.wet_gain;

            // M/S width on final output.
            let mid = (mixed_l + mixed_r) * 0.5;
            let side = (mixed_l - mixed_r) * 0.5 * output_width;
            *left = (mid + side) * out_gain;
            *right = (mid - side) * out_gain;

            peak[0] = peak[0].max(left.abs());
            peak[1] = peak[1].max(right.abs());
        }

        if p.editor_state.is_open() {
            let grains_audible = self.shimmer_level > 0.0 && self.smooth_blend < 1.0;
            let shown = if grains_audible { usize::MAX } else { 0 };
            self.meters.publish(peak, self.pool.phases().take(shown));
        }

        ProcessStatus::Tail((tail_seconds(p, self.tempo_bpm) * self.sample_rate) as u32)
    }
}

impl ClapPlugin for ShimmerGranular {
    const CLAP_ID: &'static str = "com.monoramens.shimmer-granular";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Granular shimmer reverb");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
        ClapFeature::Reverb,
    ];
}

impl Vst3Plugin for ShimmerGranular {
    const VST3_CLASS_ID: [u8; 16] = *b"ShimmerGranular1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Reverb];
}

nih_export_clap!(ShimmerGranular);
nih_export_vst3!(ShimmerGranular);

pub use ShimmerGranular as PluginType;
