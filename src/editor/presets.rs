use super::{CREAM, PitchMode, ShimmerMode, ShimmerParams, haze_icon, palette, set};
use nih_plug::prelude::{Param, ParamSetter};
use nih_plug_egui::egui;

#[derive(Clone, Copy)]
struct Preset {
    shimmer_mode: ShimmerMode,
    dry_wet: f32,
    env_attack: f32,
    env_attack_curve: f32,
    env_hold: f32,
    env_release_curve: f32,
    gd_detune: f32,
    gd_duck: f32,
    gd_hpf: f32,
    gd_lpf: f32,
    gd_mix: f32,
    gd_pan: f32,
    grain_delay_division: i32,
    grain_delay_feedback: f32,
    grain_delay_mode: i32,
    grain_delay_sync: bool,
    grain_delay_time_ms: f32,
    grain_density: f32,
    grain_size_ms: f32,
    output_gain: f32,
    output_width: f32,
    pitch_jitter: f32,
    pitch_mode: PitchMode,
    pitch_shift_semitones: f32,
    position_jitter: f32,
    regen: f32,
    shimmer_enabled: bool,
    tail_diffusion: f32,
    tail_feedback: f32,
    tail_hpf: f32,
    tail_lpf: f32,
    tail_mix: f32,
    tail_modulation_ms: f32,
    tail_time_ms: f32,
    tone_spread: f32,
}

const BASE: Preset = Preset {
    shimmer_mode: ShimmerMode::Granular,
    dry_wet: 0.42,
    env_attack: 0.5,
    env_attack_curve: 0.0,
    env_hold: 0.0,
    env_release_curve: 1.0,
    gd_detune: 0.0,
    gd_duck: 0.0,
    gd_hpf: 20.0,
    gd_lpf: 20000.0,
    gd_mix: 1.0,
    gd_pan: 0.0,
    grain_delay_division: 6,
    grain_delay_feedback: 0.4,
    grain_delay_mode: 0,
    grain_delay_sync: false,
    grain_delay_time_ms: 250.0,
    grain_density: 32.0,
    grain_size_ms: 100.0,
    output_gain: 0.8,
    output_width: 1.0,
    pitch_jitter: 0.0,
    pitch_mode: PitchMode::Tuned,
    pitch_shift_semitones: 12.0,
    position_jitter: 0.2,
    regen: 0.42,
    shimmer_enabled: true,
    tail_diffusion: 0.8,
    tail_feedback: 0.76,
    tail_hpf: 120.0,
    tail_lpf: 6000.0,
    tail_mix: 0.62,
    tail_modulation_ms: 3.5,
    tail_time_ms: 2400.0,
    tone_spread: 1.0,
};

static PRESETS: [(&str, &str, &str, Preset); 40] = [
    (
        "Celestial Octave",
        "Ambient",
        "Spacious octave shimmer",
        Preset { ..BASE },
    ),
    (
        "Dark Underworld",
        "Cinematic",
        "Dark, lower-octave tail",
        Preset {
            dry_wet: 0.48,
            grain_density: 28.0,
            grain_size_ms: 140.0,
            pitch_shift_semitones: -12.0,
            regen: 0.38,
            tail_diffusion: 0.6,
            tail_feedback: 0.78,
            tail_hpf: 80.0,
            tail_lpf: 3500.0,
            tail_mix: 0.6,
            tail_modulation_ms: 2.0,
            tail_time_ms: 2800.0,
            ..BASE
        },
    ),
    (
        "Orbiting Clouds",
        "Ambient",
        "Layered shifting intervals",
        Preset {
            dry_wet: 0.5,
            grain_density: 38.0,
            grain_size_ms: 180.0,
            output_gain: 0.75,
            output_width: 1.2,
            pitch_jitter: 9.0,
            pitch_mode: PitchMode::Orbit,
            position_jitter: 0.45,
            regen: 0.32,
            tail_diffusion: 0.6,
            tail_mix: 0.5,
            tail_modulation_ms: 5.0,
            tail_time_ms: 3200.0,
            ..BASE
        },
    ),
    (
        "Fifth Horizon",
        "Guitar",
        "Shimmer up a perfect fifth",
        Preset {
            dry_wet: 0.38,
            grain_density: 30.0,
            grain_size_ms: 90.0,
            output_gain: 1.0,
            pitch_shift_semitones: 7.0,
            regen: 0.3,
            tail_diffusion: 0.6,
            tail_feedback: 0.7,
            tail_lpf: 8500.0,
            tail_mix: 0.58,
            tail_modulation_ms: 2.0,
            tail_time_ms: 1800.0,
            ..BASE
        },
    ),
    (
        "Crystal Echoes",
        "Dub",
        "Tempo-synced bright echoes",
        Preset {
            dry_wet: 0.38,
            gd_duck: 0.4,
            gd_hpf: 220.0,
            grain_delay_division: 8,
            grain_delay_feedback: 0.55,
            grain_delay_sync: true,
            grain_density: 26.0,
            grain_size_ms: 45.0,
            output_gain: 1.0,
            regen: 0.2,
            tail_diffusion: 0.6,
            tail_feedback: 0.58,
            tail_mix: 0.7,
            tail_modulation_ms: 2.0,
            tail_time_ms: 900.0,
            ..BASE
        },
    ),
    (
        "Granular Scatter",
        "Glitch",
        "Scattered granular texture",
        Preset {
            dry_wet: 0.45,
            env_attack: 0.1,
            env_hold: 0.15,
            gd_detune: 20.0,
            grain_delay_feedback: 0.5,
            grain_delay_time_ms: 370.0,
            grain_density: 55.0,
            grain_size_ms: 35.0,
            pitch_jitter: 35.0,
            pitch_shift_semitones: 0.0,
            position_jitter: 0.8,
            regen: 0.2,
            tail_diffusion: 0.6,
            tail_feedback: 0.6,
            tail_mix: 0.5,
            tail_modulation_ms: 2.0,
            tail_time_ms: 1200.0,
            ..BASE
        },
    ),
    (
        "Soft Halo",
        "Vocal",
        "Soft and subtle shimmer",
        Preset {
            dry_wet: 0.25,
            env_attack: 0.4,
            env_attack_curve: -0.5,
            env_hold: 0.1,
            env_release_curve: 0.5,
            gd_mix: 0.35,
            grain_density: 35.0,
            grain_size_ms: 160.0,
            output_gain: 1.0,
            regen: 0.18,
            tail_diffusion: 0.6,
            tail_feedback: 0.66,
            tail_lpf: 4800.0,
            tail_mix: 0.38,
            tail_modulation_ms: 2.0,
            tail_time_ms: 1700.0,
            ..BASE
        },
    ),
    (
        "Frozen Cathedral",
        "Cinematic",
        "Long, immersive reverb",
        Preset {
            dry_wet: 0.55,
            grain_density: 40.0,
            grain_size_ms: 240.0,
            output_gain: 0.7,
            position_jitter: 0.3,
            regen: 0.48,
            tail_diffusion: 0.9,
            tail_feedback: 0.9,
            tail_mix: 0.55,
            tail_modulation_ms: 4.0,
            tail_time_ms: 5000.0,
            ..BASE
        },
    ),
    (
        "Ducked Starlight",
        "Vocal",
        "Ducked rhythmic delay",
        Preset {
            dry_wet: 0.4,
            gd_duck: 0.75,
            gd_hpf: 350.0,
            gd_lpf: 7000.0,
            grain_delay_feedback: 0.45,
            grain_delay_sync: true,
            grain_density: 20.0,
            grain_size_ms: 60.0,
            output_gain: 1.0,
            regen: 0.25,
            tail_diffusion: 0.6,
            tail_feedback: 0.68,
            tail_mix: 0.5,
            tail_modulation_ms: 2.0,
            tail_time_ms: 1600.0,
            ..BASE
        },
    ),
    (
        "Warm Space",
        "Acoustic",
        "Warm reverb without shimmer",
        Preset {
            dry_wet: 0.3,
            gd_mix: 0.0,
            grain_delay_feedback: 0.15,
            grain_density: 20.0,
            grain_size_ms: 60.0,
            output_gain: 1.0,
            regen: 0.0,
            shimmer_enabled: false,
            tail_diffusion: 0.75,
            tail_feedback: 0.7,
            tail_lpf: 4500.0,
            tail_mix: 0.0,
            tail_modulation_ms: 2.0,
            tail_time_ms: 1400.0,
            ..BASE
        },
    ),
    (
        "Silk Aurora",
        "Ambient",
        "Smooth octave swell",
        Preset {
            dry_wet: 0.52,
            grain_delay_time_ms: 620.0,
            grain_size_ms: 285.0,
            output_width: 1.45,
            shimmer_mode: ShimmerMode::Smooth,
            tail_mix: 0.48,
            tail_modulation_ms: 5.0,
            tail_time_ms: 4650.0,
            ..BASE
        },
    ),
    (
        "Still Water",
        "Ambient",
        "Slow unison drift",
        Preset {
            gd_detune: 9.0,
            gd_mix: 0.28,
            grain_density: 16.0,
            grain_size_ms: 340.0,
            pitch_jitter: 13.0,
            pitch_shift_semitones: 0.0,
            tail_modulation_ms: 6.0,
            tail_time_ms: 3900.0,
            ..BASE
        },
    ),
    (
        "Lunar Choir",
        "Ambient",
        "Soft layered fifths",
        Preset {
            dry_wet: 0.58,
            grain_density: 54.0,
            grain_size_ms: 220.0,
            output_width: 1.6,
            pitch_mode: PitchMode::Orbit,
            pitch_shift_semitones: 7.0,
            tail_hpf: 240.0,
            tail_lpf: 5400.0,
            tail_time_ms: 4200.0,
            ..BASE
        },
    ),
    (
        "High Latitude",
        "Ambient",
        "Airy double octave",
        Preset {
            gd_hpf: 440.0,
            gd_mix: 0.45,
            grain_size_ms: 190.0,
            pitch_shift_semitones: 24.0,
            regen: 0.16,
            shimmer_mode: ShimmerMode::Smooth,
            tail_lpf: 11500.0,
            tail_mix: 0.32,
            tail_time_ms: 3650.0,
            ..BASE
        },
    ),
    (
        "Iron Vault",
        "Cinematic",
        "Deep metallic echoes",
        Preset {
            gd_lpf: 3200.0,
            grain_delay_feedback: 0.52,
            grain_delay_time_ms: 480.0,
            grain_size_ms: 180.0,
            pitch_shift_semitones: -19.0,
            tail_diffusion: 0.24,
            tail_modulation_ms: 0.5,
            tail_time_ms: 4400.0,
            ..BASE
        },
    ),
    (
        "Slow Eclipse",
        "Cinematic",
        "Descending smooth fifth",
        Preset {
            dry_wet: 0.56,
            grain_delay_time_ms: 890.0,
            grain_size_ms: 310.0,
            pitch_shift_semitones: -7.0,
            shimmer_mode: ShimmerMode::Smooth,
            tail_feedback: 0.86,
            tail_lpf: 2900.0,
            tail_mix: 0.44,
            tail_time_ms: 5300.0,
            ..BASE
        },
    ),
    (
        "Star Gate",
        "Cinematic",
        "Wide rising harmonies",
        Preset {
            dry_wet: 0.6,
            gd_detune: 16.0,
            grain_delay_mode: 2,
            grain_size_ms: 270.0,
            output_gain: 0.68,
            output_width: 1.75,
            pitch_mode: PitchMode::Orbit,
            pitch_shift_semitones: 19.0,
            regen: 0.26,
            tail_time_ms: 5700.0,
            ..BASE
        },
    ),
    (
        "Dust Storm",
        "Cinematic",
        "Dense detuned rumble",
        Preset {
            gd_lpf: 1900.0,
            grain_density: 82.0,
            grain_size_ms: 88.0,
            pitch_jitter: 87.0,
            pitch_shift_semitones: -24.0,
            position_jitter: 0.92,
            regen: 0.22,
            tail_lpf: 2400.0,
            tail_time_ms: 3400.0,
            ..BASE
        },
    ),
    (
        "Velvet Lead",
        "Vocal",
        "Ducked upper harmony",
        Preset {
            dry_wet: 0.23,
            gd_duck: 0.85,
            gd_hpf: 310.0,
            gd_lpf: 6800.0,
            pitch_shift_semitones: 7.0,
            regen: 0.13,
            shimmer_mode: ShimmerMode::Smooth,
            tail_mix: 0.32,
            tail_time_ms: 1550.0,
            ..BASE
        },
    ),
    (
        "Close Double",
        "Vocal",
        "Short detuned double",
        Preset {
            dry_wet: 0.22,
            gd_detune: 14.0,
            grain_delay_feedback: 0.06,
            grain_delay_time_ms: 26.0,
            grain_size_ms: 55.0,
            pitch_shift_semitones: 0.0,
            regen: 0.0,
            shimmer_mode: ShimmerMode::Smooth,
            tail_mix: 0.82,
            tail_time_ms: 460.0,
            ..BASE
        },
    ),
    (
        "Breath Bloom",
        "Vocal",
        "Bright octave after phrases",
        Preset {
            dry_wet: 0.3,
            gd_duck: 0.92,
            gd_hpf: 520.0,
            grain_density: 42.0,
            grain_size_ms: 155.0,
            pitch_shift_semitones: 12.0,
            regen: 0.2,
            tail_lpf: 10200.0,
            tail_time_ms: 2700.0,
            ..BASE
        },
    ),
    (
        "Choir Loft",
        "Vocal",
        "Wide soft choir",
        Preset {
            dry_wet: 0.32,
            env_attack: 0.72,
            env_attack_curve: -0.6,
            grain_density: 48.0,
            grain_size_ms: 205.0,
            output_width: 1.42,
            pitch_mode: PitchMode::Orbit,
            pitch_shift_semitones: 5.0,
            tail_mix: 0.37,
            tail_time_ms: 3050.0,
            ..BASE
        },
    ),
    (
        "Copper Slap",
        "Guitar",
        "Single warm slapback",
        Preset {
            dry_wet: 0.29,
            gd_lpf: 3900.0,
            grain_delay_feedback: 0.08,
            grain_delay_time_ms: 105.0,
            pitch_shift_semitones: 0.0,
            regen: 0.04,
            shimmer_mode: ShimmerMode::Smooth,
            tail_mix: 0.84,
            tail_time_ms: 650.0,
            ..BASE
        },
    ),
    (
        "Glass Arches",
        "Guitar",
        "Ping-pong fifths",
        Preset {
            dry_wet: 0.36,
            grain_delay_division: 8,
            grain_delay_feedback: 0.48,
            grain_delay_mode: 1,
            grain_delay_sync: true,
            grain_size_ms: 75.0,
            pitch_shift_semitones: 7.0,
            regen: 0.24,
            tail_time_ms: 2050.0,
            ..BASE
        },
    ),
    (
        "Pedal Steel",
        "Guitar",
        "Smooth fourth above",
        Preset {
            dry_wet: 0.31,
            gd_mix: 0.18,
            grain_size_ms: 135.0,
            output_width: 1.32,
            pitch_shift_semitones: 5.0,
            regen: 0.21,
            shimmer_mode: ShimmerMode::Smooth,
            tail_modulation_ms: 2.0,
            tail_time_ms: 2150.0,
            ..BASE
        },
    ),
    (
        "Fuzz Halo",
        "Guitar",
        "Rough classic shimmer",
        Preset {
            dry_wet: 0.34,
            gd_lpf: 4600.0,
            grain_delay_time_ms: 175.0,
            grain_density: 25.0,
            grain_size_ms: 58.0,
            pitch_jitter: 24.0,
            pitch_mode: PitchMode::Classic,
            pitch_shift_semitones: 0.0,
            tail_diffusion: 0.52,
            tail_time_ms: 1350.0,
            ..BASE
        },
    ),
    (
        "Snap Chamber",
        "Drums",
        "Tight early room",
        Preset {
            dry_wet: 0.19,
            gd_mix: 0.0,
            output_width: 0.85,
            regen: 0.0,
            shimmer_enabled: false,
            tail_diffusion: 0.52,
            tail_feedback: 0.31,
            tail_hpf: 270.0,
            tail_lpf: 9100.0,
            tail_mix: 0.0,
            tail_modulation_ms: 0.0,
            tail_time_ms: 280.0,
            ..BASE
        },
    ),
    (
        "Tin Roof",
        "Drums",
        "Short metallic grains",
        Preset {
            dry_wet: 0.24,
            env_attack: 0.03,
            env_hold: 0.28,
            env_release_curve: -0.7,
            grain_delay_feedback: 0.18,
            grain_delay_time_ms: 43.0,
            grain_density: 68.0,
            grain_size_ms: 18.0,
            pitch_mode: PitchMode::Classic,
            regen: 0.1,
            tail_mix: 0.46,
            tail_time_ms: 420.0,
            ..BASE
        },
    ),
    (
        "Triplet Hats",
        "Drums",
        "Triplet high echoes",
        Preset {
            dry_wet: 0.28,
            gd_hpf: 1050.0,
            grain_delay_division: 11,
            grain_delay_feedback: 0.28,
            grain_delay_mode: 1,
            grain_delay_sync: true,
            grain_density: 64.0,
            grain_size_ms: 24.0,
            pitch_shift_semitones: 7.0,
            regen: 0.09,
            tail_time_ms: 540.0,
            ..BASE
        },
    ),
    (
        "Kick Tunnel",
        "Drums",
        "Narrow low reflection",
        Preset {
            dry_wet: 0.17,
            gd_lpf: 1600.0,
            grain_delay_feedback: 0.22,
            grain_delay_time_ms: 84.0,
            output_width: 0.48,
            pitch_shift_semitones: -12.0,
            regen: 0.06,
            shimmer_mode: ShimmerMode::Smooth,
            tail_time_ms: 720.0,
            tone_spread: 0.25,
            ..BASE
        },
    ),
    (
        "Tape Ferry",
        "Dub",
        "Filtered stereo repeats",
        Preset {
            gd_detune: 7.0,
            gd_hpf: 170.0,
            gd_lpf: 3300.0,
            grain_delay_division: 6,
            grain_delay_feedback: 0.68,
            grain_delay_sync: true,
            pitch_shift_semitones: 0.0,
            regen: 0.15,
            shimmer_mode: ShimmerMode::Smooth,
            tail_mix: 0.8,
            tail_time_ms: 1900.0,
            ..BASE
        },
    ),
    (
        "Offbeat Lime",
        "Dub",
        "Bouncing eighths",
        Preset {
            gd_lpf: 5200.0,
            gd_pan: -0.22,
            grain_delay_division: 8,
            grain_delay_feedback: 0.61,
            grain_delay_mode: 1,
            grain_delay_sync: true,
            grain_size_ms: 52.0,
            pitch_shift_semitones: 0.0,
            regen: 0.14,
            tail_mix: 0.77,
            tail_time_ms: 1100.0,
            ..BASE
        },
    ),
    (
        "Sub Station",
        "Dub",
        "Low octave half notes",
        Preset {
            gd_duck: 0.53,
            gd_hpf: 95.0,
            gd_lpf: 2300.0,
            grain_delay_division: 4,
            grain_delay_feedback: 0.56,
            grain_delay_sync: true,
            grain_size_ms: 195.0,
            pitch_shift_semitones: -12.0,
            regen: 0.18,
            tail_time_ms: 2600.0,
            ..BASE
        },
    ),
    (
        "Side Alley",
        "Dub",
        "Wide mid-side triplets",
        Preset {
            gd_lpf: 4800.0,
            gd_pan: 0.24,
            grain_delay_division: 7,
            grain_delay_feedback: 0.51,
            grain_delay_mode: 2,
            grain_delay_sync: true,
            output_width: 1.56,
            pitch_shift_semitones: 3.0,
            regen: 0.22,
            shimmer_mode: ShimmerMode::Smooth,
            tail_time_ms: 1450.0,
            ..BASE
        },
    ),
    (
        "Pixel Rain",
        "Glitch",
        "Sparse micro grains",
        Preset {
            env_attack: 0.04,
            grain_delay_division: 10,
            grain_delay_mode: 1,
            grain_delay_sync: true,
            grain_density: 14.0,
            grain_size_ms: 12.0,
            pitch_jitter: 165.0,
            position_jitter: 0.98,
            regen: 0.12,
            tail_mix: 0.86,
            tail_time_ms: 610.0,
            ..BASE
        },
    ),
    (
        "Broken Clock",
        "Glitch",
        "Stuttering clusters",
        Preset {
            env_attack: 0.08,
            env_hold: 0.42,
            grain_delay_division: 12,
            grain_delay_feedback: 0.59,
            grain_delay_sync: true,
            grain_density: 37.0,
            grain_size_ms: 29.0,
            pitch_mode: PitchMode::Orbit,
            pitch_shift_semitones: -5.0,
            position_jitter: 0.67,
            regen: 0.16,
            tail_time_ms: 850.0,
            ..BASE
        },
    ),
    (
        "Radio Moths",
        "Glitch",
        "Band-limited flutter",
        Preset {
            gd_hpf: 1450.0,
            gd_lpf: 2850.0,
            grain_delay_time_ms: 78.0,
            grain_density: 76.0,
            grain_size_ms: 41.0,
            pitch_jitter: 255.0,
            pitch_mode: PitchMode::Classic,
            pitch_shift_semitones: -17.0,
            regen: 0.09,
            tail_mix: 0.81,
            tail_time_ms: 980.0,
            ..BASE
        },
    ),
    (
        "Prism Dust",
        "Glitch",
        "Fast scattered harmonies",
        Preset {
            gd_detune: 32.0,
            grain_delay_mode: 2,
            grain_density: 94.0,
            grain_size_ms: 19.0,
            pitch_jitter: 69.0,
            pitch_mode: PitchMode::Orbit,
            pitch_shift_semitones: 24.0,
            position_jitter: 0.89,
            regen: 0.15,
            tail_time_ms: 1520.0,
            ..BASE
        },
    ),
    (
        "Piano Felt",
        "Acoustic",
        "Soft dark room",
        Preset {
            dry_wet: 0.24,
            gd_mix: 0.0,
            regen: 0.0,
            shimmer_enabled: false,
            tail_diffusion: 0.91,
            tail_feedback: 0.56,
            tail_lpf: 3700.0,
            tail_mix: 0.0,
            tail_modulation_ms: 0.8,
            tail_time_ms: 980.0,
            tone_spread: 0.64,
            ..BASE
        },
    ),
    (
        "String Hall",
        "Acoustic",
        "Natural wide hall",
        Preset {
            dry_wet: 0.36,
            gd_mix: 0.0,
            output_width: 1.28,
            regen: 0.0,
            shimmer_enabled: false,
            tail_diffusion: 0.94,
            tail_feedback: 0.81,
            tail_hpf: 155.0,
            tail_lpf: 8200.0,
            tail_mix: 0.0,
            tail_modulation_ms: 1.4,
            tail_time_ms: 3350.0,
            ..BASE
        },
    ),
];

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Column {
    #[default]
    Number,
    Name,
    Style,
    Mode,
    Tail,
}

#[derive(Default)]
pub(super) struct Browser {
    pub(super) open: bool,
    selected: Option<usize>,
    query: String,
    style: Option<&'static str>,
    sort: Column,
    descending: bool,
}

impl Browser {
    pub(super) fn current_name(&mut self, params: &ShimmerParams) -> String {
        if let Some(i) = PRESETS.iter().position(|entry| entry.3.matches(params)) {
            self.selected = Some(i);
            PRESETS[i].0.to_owned()
        } else if let Some(i) = self.selected {
            format!("{} *", PRESETS[i].0)
        } else {
            "Custom".to_owned()
        }
    }

    /// Loads the neighbour of the last chosen preset, wrapping at both ends.
    pub(super) fn step(&mut self, by: isize, params: &ShimmerParams, setter: &ParamSetter) {
        let next = neighbour(self.selected, by);
        PRESETS[next].3.apply(params, setter);
        self.selected = Some(next);
    }

    fn rows(&self) -> Vec<usize> {
        let query = self.query.trim().to_ascii_lowercase();
        let mut rows: Vec<_> = (0..PRESETS.len())
            .filter(|&i| {
                let (name, style, description, preset) = PRESETS[i];
                self.style.is_none_or(|s| s == style)
                    && (query.is_empty()
                        || [name, style, description, preset.mode()]
                            .iter()
                            .any(|s| s.to_ascii_lowercase().contains(&query)))
            })
            .collect();
        rows.sort_by(|&a, &b| {
            let left = PRESETS[a];
            let right = PRESETS[b];
            let order = match self.sort {
                Column::Number => a.cmp(&b),
                Column::Name => left.0.cmp(right.0),
                Column::Style => left.1.cmp(right.1),
                Column::Mode => left.3.mode().cmp(right.3.mode()),
                Column::Tail => left.3.tail_time_ms.total_cmp(&right.3.tail_time_ms),
            };
            (if self.descending {
                order.reverse()
            } else {
                order
            })
            .then_with(|| left.0.cmp(right.0))
        });
        rows
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        params: &ShimmerParams,
        setter: &ParamSetter,
    ) {
        if !self.open {
            return;
        }
        let colors = palette(ctx.style().visuals.dark_mode);
        let frame = egui::Frame::popup(&ctx.style())
            .fill(colors.panel)
            .stroke(egui::Stroke::new(1.0, colors.edge))
            .inner_margin(12);
        let modal = egui::Modal::new("preset_browser".into())
            .frame(frame)
            .show(ctx, |ui| {
                let visuals = ui.visuals_mut();
                visuals.extreme_bg_color = colors.button;
                visuals.window_fill = colors.panel;
                visuals.widgets.inactive.weak_bg_fill = colors.button;
                visuals.widgets.inactive.fg_stroke.color = colors.text;
                visuals.widgets.hovered.weak_bg_fill = colors.hover;
                visuals.widgets.noninteractive.fg_stroke.color = colors.text;
                visuals.selection.bg_fill = colors.active;
                visuals.selection.stroke.color = CREAM;
                ui.spacing_mut().interact_size.y = 24.0;
                let current = self.current_name(params);
                ui.set_width((ctx.screen_rect().width() - 40.0).clamp(1.0, 640.0));
                ui.horizontal(|ui| {
                    haze_icon(ui);
                    ui.heading(egui::RichText::new("Factory presets").color(colors.title));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if super::button(ui, "Close", false, 56.0) {
                            self.open = false;
                        }
                    });
                });
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    let search_width = ui.available_width() - 246.0;
                    ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text(
                                egui::RichText::new("Search presets")
                                    .color(colors.text.lerp_to_gamma(colors.button, 0.22)),
                            )
                            .desired_width(search_width),
                    );
                    egui::ComboBox::from_id_salt("style")
                        .width(122.0)
                        .selected_text(self.style.unwrap_or("All styles"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.style, None, "All styles");
                            let styles: std::collections::BTreeSet<_> =
                                PRESETS.iter().map(|p| p.1).collect();
                            for style in styles {
                                ui.selectable_value(&mut self.style, Some(style), style);
                            }
                        });
                    if ui.button("Reset filters").clicked() {
                        self.query.clear();
                        self.style = None;
                    }
                });
                ui.add_space(4.0);
                let width = ui.available_width() - 14.0;
                let widths = [0.08, 0.34, 0.22, 0.19, 0.17].map(|f| f * width);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for ((col, label), w) in [
                        (Column::Number, "#"),
                        (Column::Name, "Name"),
                        (Column::Style, "Style"),
                        (Column::Mode, "Mode"),
                        (Column::Tail, "Tail"),
                    ]
                    .into_iter()
                    .zip(widths)
                    {
                        let (rect, response) =
                            ui.allocate_exact_size(egui::vec2(w, 25.0), egui::Sense::click());
                        let active = col == self.sort;
                        let painter = ui.painter();
                        painter.rect_filled(
                            rect,
                            0.0,
                            if active || response.hovered() {
                                colors.active
                            } else {
                                colors.well
                            },
                        );
                        let start = rect.left_center() + egui::vec2(6.0, 0.0);
                        let title = painter.text(
                            start,
                            egui::Align2::LEFT_CENTER,
                            label,
                            egui::FontId::proportional(13.0),
                            CREAM,
                        );
                        if active {
                            let pos = title.right_center() + egui::vec2(10.0, 0.0);
                            let y = if self.descending { 2.5 } else { -2.5 };
                            painter.add(egui::Shape::convex_polygon(
                                vec![
                                    pos + egui::vec2(-4.0, -y),
                                    pos + egui::vec2(4.0, -y),
                                    pos + egui::vec2(0.0, y),
                                ],
                                super::AMBER,
                                egui::Stroke::NONE,
                            ));
                        }
                        if response.clicked() {
                            self.descending = self.sort == col && !self.descending;
                            self.sort = col;
                        }
                    }
                });
                let rows = self.rows();
                ui.spacing_mut().item_spacing.y = 1.0;
                egui::ScrollArea::vertical()
                    .id_salt((self.sort as u8, self.descending, self.style))
                    .max_height(ctx.screen_rect().height() * 0.62)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if rows.is_empty() {
                            ui.label("No matching presets");
                        }
                        for (row, &i) in rows.iter().enumerate() {
                            let (name, style, description, preset) = PRESETS[i];
                            let (rect, response) = ui
                                .allocate_exact_size(egui::vec2(width, 26.0), egui::Sense::click());
                            if ui.is_rect_visible(rect) {
                                let selected = self.selected == Some(i);
                                let fill = if selected {
                                    colors.active
                                } else if response.hovered() {
                                    colors.hover
                                } else if row % 2 == 0 {
                                    colors.button
                                } else {
                                    colors.panel
                                };
                                ui.painter().rect_filled(rect, 2.0, fill);
                                let mut x = rect.left();
                                let number = format!("{:02}", i + 1);
                                let tail = format!("{:.2} s", preset.tail_time_ms / 1000.0);
                                for (text, w) in
                                    [number.as_str(), name, style, preset.mode(), tail.as_str()]
                                        .into_iter()
                                        .zip(widths)
                                {
                                    ui.painter().text(
                                        egui::pos2(x + 6.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        text,
                                        egui::FontId::proportional(14.0),
                                        if selected { CREAM } else { colors.text },
                                    );
                                    x += w;
                                }
                            }
                            if response.on_hover_text(description).clicked() {
                                preset.apply(params, setter);
                                self.selected = Some(i);
                                self.open = false;
                            }
                        }
                    });
                ui.add_space(6.0);
                ui.separator();
                ui.label(format!(
                    "{} / {}    ·    {}",
                    rows.len(),
                    PRESETS.len(),
                    current
                ));
            });
        if modal.should_close() {
            self.open = false;
        }
    }
}

fn neighbour(selected: Option<usize>, by: isize) -> usize {
    let count = PRESETS.len() as isize;
    match selected {
        Some(i) => (i as isize + by).rem_euclid(count) as usize,
        None if by < 0 => PRESETS.len() - 1,
        None => 0,
    }
}

impl Preset {
    fn mode(&self) -> &'static str {
        if !self.shimmer_enabled {
            return "Reverb";
        }
        if self.shimmer_mode == ShimmerMode::Smooth {
            return "Smooth";
        }
        match self.pitch_mode {
            PitchMode::Classic => "Classic",
            PitchMode::Tuned => "Tuned",
            PitchMode::Orbit => "Orbit",
        }
    }

    fn apply(self, params: &ShimmerParams, setter: &ParamSetter) {
        set(setter, &params.shimmer_mode, self.shimmer_mode);
        set(setter, &params.dry_wet, self.dry_wet);
        set(setter, &params.env_attack, self.env_attack);
        set(setter, &params.env_attack_curve, self.env_attack_curve);
        set(setter, &params.env_hold, self.env_hold);
        set(setter, &params.env_release_curve, self.env_release_curve);
        set(setter, &params.gd_detune, self.gd_detune);
        set(setter, &params.gd_duck, self.gd_duck);
        set(setter, &params.gd_hpf, self.gd_hpf);
        set(setter, &params.gd_lpf, self.gd_lpf);
        set(setter, &params.gd_mix, self.gd_mix);
        set(setter, &params.gd_pan, self.gd_pan);
        set(
            setter,
            &params.grain_delay_division,
            self.grain_delay_division,
        );
        set(
            setter,
            &params.grain_delay_feedback,
            self.grain_delay_feedback,
        );
        set(setter, &params.grain_delay_mode, self.grain_delay_mode);
        set(setter, &params.grain_delay_sync, self.grain_delay_sync);
        set(
            setter,
            &params.grain_delay_time_ms,
            self.grain_delay_time_ms,
        );
        set(setter, &params.grain_density, self.grain_density);
        set(setter, &params.grain_size_ms, self.grain_size_ms);
        set(setter, &params.output_gain, self.output_gain);
        set(setter, &params.output_width, self.output_width);
        set(setter, &params.pitch_jitter, self.pitch_jitter);
        set(setter, &params.pitch_mode, self.pitch_mode);
        set(
            setter,
            &params.pitch_shift_semitones,
            self.pitch_shift_semitones,
        );
        set(setter, &params.position_jitter, self.position_jitter);
        set(setter, &params.regen, self.regen);
        set(setter, &params.shimmer_enabled, self.shimmer_enabled);
        set(setter, &params.tail_diffusion, self.tail_diffusion);
        set(setter, &params.tail_feedback, self.tail_feedback);
        set(setter, &params.tail_hpf, self.tail_hpf);
        set(setter, &params.tail_lpf, self.tail_lpf);
        set(setter, &params.tail_mix, self.tail_mix);
        set(setter, &params.tail_modulation_ms, self.tail_modulation_ms);
        set(setter, &params.tail_time_ms, self.tail_time_ms);
        set(setter, &params.tone_spread, self.tone_spread);
    }

    fn matches(self, params: &ShimmerParams) -> bool {
        // Compare in host units so skewed frequencies survive the f32 round trip.
        fn same<P: Param>(param: &P, value: P::Plain) -> bool {
            (param.unmodulated_normalized_value() - param.preview_normalized(value)).abs() < 1e-6
        }
        same(&params.shimmer_mode, self.shimmer_mode)
            && same(&params.dry_wet, self.dry_wet)
            && same(&params.env_attack, self.env_attack)
            && same(&params.env_attack_curve, self.env_attack_curve)
            && same(&params.env_hold, self.env_hold)
            && same(&params.env_release_curve, self.env_release_curve)
            && same(&params.gd_detune, self.gd_detune)
            && same(&params.gd_duck, self.gd_duck)
            && same(&params.gd_hpf, self.gd_hpf)
            && same(&params.gd_lpf, self.gd_lpf)
            && same(&params.gd_mix, self.gd_mix)
            && same(&params.gd_pan, self.gd_pan)
            && same(&params.grain_delay_division, self.grain_delay_division)
            && same(&params.grain_delay_feedback, self.grain_delay_feedback)
            && same(&params.grain_delay_mode, self.grain_delay_mode)
            && same(&params.grain_delay_sync, self.grain_delay_sync)
            && same(&params.grain_delay_time_ms, self.grain_delay_time_ms)
            && same(&params.grain_density, self.grain_density)
            && same(&params.grain_size_ms, self.grain_size_ms)
            && same(&params.output_gain, self.output_gain)
            && same(&params.output_width, self.output_width)
            && same(&params.pitch_jitter, self.pitch_jitter)
            && same(&params.pitch_mode, self.pitch_mode)
            && same(&params.pitch_shift_semitones, self.pitch_shift_semitones)
            && same(&params.position_jitter, self.position_jitter)
            && same(&params.regen, self.regen)
            && same(&params.shimmer_enabled, self.shimmer_enabled)
            && same(&params.tail_diffusion, self.tail_diffusion)
            && same(&params.tail_feedback, self.tail_feedback)
            && same(&params.tail_hpf, self.tail_hpf)
            && same(&params.tail_lpf, self.tail_lpf)
            && same(&params.tail_mix, self.tail_mix)
            && same(&params.tail_modulation_ms, self.tail_modulation_ms)
            && same(&params.tail_time_ms, self.tail_time_ms)
            && same(&params.tone_spread, self.tone_spread)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factory_browser_filters_and_sorts() {
        let mut browser = Browser::default();
        assert_eq!(browser.rows(), (0..40).collect::<Vec<_>>());
        browser.style = Some("Ambient");
        browser.query = "sMoOtH".into();
        assert_eq!(browser.rows(), vec![10, 13]);
        browser.sort = Column::Tail;
        assert_eq!(browser.rows(), vec![13, 10]);
        browser.descending = true;
        assert_eq!(browser.rows(), vec![10, 13]);
        browser.query = "missing".into();
        assert!(browser.rows().is_empty());
    }

    #[test]
    fn stepping_wraps_and_starts_at_the_nearest_end() {
        assert_eq!(neighbour(None, 1), 0);
        assert_eq!(neighbour(None, -1), 39);
        assert_eq!(neighbour(Some(39), 1), 0);
        assert_eq!(neighbour(Some(0), -1), 39);
        assert_eq!(neighbour(Some(5), 1), 6);
    }

    #[test]
    fn factory_values_round_trip() {
        let params = ShimmerParams::default();
        for (i, &(name, _, _, preset)) in PRESETS.iter().enumerate() {
            assert!(!PRESETS[..i].iter().any(|p| p.0 == name));
            macro_rules! check {
                ($field:ident) => {{
                    let p = &params.$field;
                    let value = preset.$field;
                    let actual = p.preview_plain(p.preview_normalized(value));
                    assert!(
                        (actual - value).abs() <= 1e-5 * value.abs().max(1.0),
                        "{name} {}",
                        stringify!($field)
                    );
                }};
            }
            check!(dry_wet);
            check!(env_attack);
            check!(env_attack_curve);
            check!(env_hold);
            check!(env_release_curve);
            check!(gd_detune);
            check!(gd_duck);
            check!(gd_hpf);
            check!(gd_lpf);
            check!(gd_mix);
            check!(gd_pan);
            check!(grain_delay_feedback);
            check!(grain_delay_time_ms);
            check!(grain_density);
            check!(grain_size_ms);
            check!(output_gain);
            check!(output_width);
            check!(pitch_jitter);
            check!(pitch_shift_semitones);
            check!(position_jitter);
            check!(regen);
            check!(tail_diffusion);
            check!(tail_feedback);
            check!(tail_hpf);
            check!(tail_lpf);
            check!(tail_mix);
            check!(tail_modulation_ms);
            check!(tail_time_ms);
            check!(tone_spread);
        }
    }
}
