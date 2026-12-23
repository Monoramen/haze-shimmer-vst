# Haze Shimmer Granular

**English** · [Русский](README.ru.md)

A stereo shimmer reverb with granular pitch shifting and delay. Haze turns incoming audio into space, from subtle reverb tails to shimmering octaves, rhythmic echoes, and granular textures. Written in Rust with [nih-plug](https://github.com/robbert-vdh/nih-plug), it is available as VST3 and CLAP.

## Haze in REAPER

| Light theme | Dark theme |
| :---: | :---: |
| ![Haze editor in light mode](assets/screenshots/editor-light.png) | ![Haze editor in dark mode](assets/screenshots/editor-dark.png) |
| ![Preset browser in light mode](assets/screenshots/presets-light.png) | ![Preset browser in dark mode](assets/screenshots/presets-dark.png) |

## Features

- Stereo reverb with early reflections, diffusion, modulation, and tail filters.
- Granular pitch shifting with **Classic**, **Tuned**, and **Orbit** modes, plus grain density, position, and detuning controls.
- Stereo, Ping Pong, and Mid/Side delay modes with free timing or host-tempo sync.
- Grain envelope with adjustable curves and four ready-made shapes.
- 40 built-in presets, tail/shimmer balance, stereo width, and output gain.

## Quick start

1. Load the VST3 or CLAP in your DAW on a stereo track or bus.
2. Click **Presets** in the header and choose a preset. An asterisk beside the name indicates edited settings.
3. Adjust **Dry/Wet**, **Tail Mix**, and **Regen**. For a send bus, set Dry/Wet to 100%.
4. In **GRAIN DELAY**, choose **SYNC** to follow the host tempo or **FREE** to set the delay in milliseconds.

Turning **GRAIN** off disables pitch shifting and its delay while leaving the reverb tail active.

## Controls

Select **Granular** or **Smooth** at the top. Granular uses the Pitch Mode, Density, Pos Jit, Drift and envelope controls. Smooth uses two overlapping pitch-shift heads; **Size** sets their window length and **Pitch** sets the interval. Tail, delay, feedback and output controls apply to both modes. Switching modes crossfades the two engines.

| Section | Purpose |
| --- | --- |
| **GRAIN** | Grain size and density, pitch, random position offset, and shimmer on/off. The buttons below the knobs set pitch in semitones. |
| **TAIL** | Tail time, feedback, diffusion, and modulation depth. |
| **TONE** | Tail filters, random grain detuning (**Drift**), and tail stereo separation (**Spread**). |
| **OUTPUT** | Dry/Wet balance, gain, output stereo width, and the balance between the tail and shimmer (**Tail Mix**). |
| **GRAIN DELAY** | Time or rhythmic division, feedback, **Regen**, delay mix, detune, ducking, filters, and stereo mode. **Regen** feeds processed shimmer back into the reverb input. |
| **ENV CURVE** | Attack and hold durations, attack and release curves, and Hann, Tukey, Smooth, and Perc shapes. |

**Adjusting knobs:** drag vertically or use the mouse wheel; hold Shift for fine control. Double-click a knob to restore its default.

**Typing values:** click the number below a knob, type a value, and press Enter or click elsewhere to apply it. Escape cancels. Units are optional, a decimal comma is accepted, and out-of-range numbers are limited to the parameter's range. Division takes a name such as `1/8T`; the envelope curves also accept `Lin`, `Log 0.5`, and `Exp 0.5`.

**Pitch Mode:** Tuned plays the selected shift; Orbit cycles through intervals relative to it (0, −5, −12, −5 semitones); Classic preserves the character of the original algorithm. For example, +12 in Tuned is one octave up. The −6 and +6 buttons set exactly six semitones.

## Presets

In **Presets**, search by name or description and filter by style. Click a column heading to sort, then click again to reverse the order. In REAPER, import the [VST3 bank](presets/Haze%20Shimmer%20Granular.rpl) via **+ → Import preset library (.rpl)**.

| Preset | Style | Character |
| --- | --- | --- |
| Celestial Octave | Ambient | Octave shimmer with a spacious tail |
| Dark Underworld | Cinematic | Dark tail with a lower octave |
| Orbiting Clouds | Ambient | Multi-voice texture in Orbit mode |
| Fifth Horizon | Guitar | Shimmer shifted up a fifth |
| Crystal Echoes | Dub | Bright, synchronized repeats |
| Granular Scatter | Glitch | Dense texture with random position and detuning |
| Soft Halo | Vocal | Soft, restrained shimmer |
| Frozen Cathedral | Cinematic | Long tail with prominent shimmer |
| Ducked Starlight | Vocal | Rhythmic delay with ducking |
| Warm Space | Acoustic | Warm reverb without shimmer |
| Silk Aurora | Ambient | Smooth octave swell |
| Still Water | Ambient | Slow unison drift |
| Lunar Choir | Ambient | Soft layered fifths |
| High Latitude | Ambient | Airy double octave |
| Iron Vault | Cinematic | Deep metallic echoes |
| Slow Eclipse | Cinematic | Descending smooth fifth |
| Star Gate | Cinematic | Wide rising harmonies |
| Dust Storm | Cinematic | Dense detuned rumble |
| Velvet Lead | Vocal | Ducked upper harmony |
| Close Double | Vocal | Short detuned double |
| Breath Bloom | Vocal | Bright octave after phrases |
| Choir Loft | Vocal | Wide soft choir |
| Copper Slap | Guitar | Single warm slapback |
| Glass Arches | Guitar | Ping-pong fifths |
| Pedal Steel | Guitar | Smooth fourth above |
| Fuzz Halo | Guitar | Rough classic shimmer |
| Snap Chamber | Drums | Tight early room |
| Tin Roof | Drums | Short metallic grains |
| Triplet Hats | Drums | Triplet high echoes |
| Kick Tunnel | Drums | Narrow low reflection |
| Tape Ferry | Dub | Filtered stereo repeats |
| Offbeat Lime | Dub | Bouncing eighths |
| Sub Station | Dub | Low octave half notes |
| Side Alley | Dub | Wide mid-side triplets |
| Pixel Rain | Glitch | Sparse micro grains |
| Broken Clock | Glitch | Stuttering clusters |
| Radio Moths | Glitch | Band-limited flutter |
| Prism Dust | Glitch | Fast scattered harmonies |
| Piano Felt | Acoustic | Soft dark room |
| String Hall | Acoustic | Natural wide hall |

## Build

You need Rust with edition 2024 support and the `cargo nih-plug` command installed. From the repository root in PowerShell:

```powershell
cargo nih-plug bundle hase_shimmer_granular --release
```

The bundles are written to `target\bundled\`. To run the standalone application:

```powershell
cargo run --bin shimmer_granular_standalone
```

On Windows, `install.sh` is intended for Bash (such as Git Bash): it builds and installs the VST3 for the current user. Pass `--system` for the system folder; this requires administrator privileges.

## License

[GPL-3.0-or-later](LICENSE).
