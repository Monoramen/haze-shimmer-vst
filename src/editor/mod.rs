use nih_plug::prelude::{BoolParam, Editor, Param, ParamSetter, Plugin};
use nih_plug_egui::egui::{self, Color32, RichText, Stroke, StrokeKind, Vec2};
use nih_plug_egui::{EguiState, create_egui_editor};
use std::sync::{Arc, atomic::Ordering};

mod graphs;
mod keyboard;
mod knob;
mod presets;
mod theme;
use graphs::Levels;
use knob::ParamKnob;
use theme::palette;

use crate::ShimmerGranular;
use crate::dsp::envelope::EnvelopeShape;
use crate::dsp::fdn::decay_seconds;
use crate::dsp::grain_pool::{ORBIT_OFFSETS, PitchMode};
use crate::dsp::shimmer::ShimmerMode;
use crate::meters::Meters;
use crate::params::ShimmerParams;

const INK: Color32 = Color32::from_rgb(37, 39, 35);
const WIDTH: u32 = 752;
const HEIGHT: u32 = 606;
/// Controls that have no effect in the current mode.
const INACTIVE_OPACITY: f32 = 0.42;

#[derive(Default)]
struct State {
    browser: presets::Browser,
    levels: Levels,
}

pub fn default_state() -> Arc<EguiState> {
    EguiState::from_size(WIDTH, HEIGHT)
}

pub fn create(params: Arc<ShimmerParams>, meters: Arc<Meters>) -> Option<Box<dyn Editor>> {
    create_egui_editor(
        params.editor_state.clone(),
        State::default(),
        |ctx, _| {
            ctx.style_mut(|s| {
                s.spacing.item_spacing = Vec2::new(8.0, 4.0);
                s.spacing.button_padding = Vec2::new(4.0, 2.0);
            });
        },
        move |ctx, setter, state| {
            let dt = ctx.input(|i| i.stable_dt).min(0.1);
            state.levels.update(&meters, dt);
            let dark = params.dark_theme.load(Ordering::Relaxed);
            theme::apply(ctx, dark);
            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(&ctx.style()).fill(palette(dark).background))
                .show(ctx, |ui| {
                    header(ui, &params, setter, state);
                    controls(ui, &params, setter, &meters, &state.levels);
                });
            state.browser.show(ctx, &params, setter);
        },
    )
}

fn compact(ui: &egui::Ui) -> bool {
    let size = ui.ctx().screen_rect().size();
    size.x < 700.0 || size.y < 590.0
}

const CREAM: Color32 = Color32::from_rgb(248, 237, 207);
const AMBER: Color32 = Color32::from_rgb(241, 202, 123);

fn haze_icon(ui: &mut egui::Ui) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("About Haze");
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, INK);
    for y in [17.0, 22.5, 28.0] {
        let points = (0..=32)
            .map(|i| {
                let t = i as f32 / 32.0;
                rect.min + Vec2::new(5.0 + t * 26.0, y - 3.0 * (t * std::f32::consts::TAU).sin())
            })
            .collect();
        painter.add(egui::Shape::line(points, Stroke::new(2.0, CREAM)));
    }
    let star = rect.min + Vec2::new(25.0, 10.0);
    for (dx, dy) in [(6.0, 0.0), (-6.0, 0.0), (0.0, 6.0), (0.0, -6.0)] {
        let side = Vec2::new(-dy, dx) * 0.35;
        painter.add(egui::Shape::convex_polygon(
            vec![star + Vec2::new(dx, dy), star + side, star - side],
            AMBER,
            Stroke::NONE,
        ));
    }

    let about = response.id.with("about");
    if response.clicked() {
        ui.memory_mut(|memory| memory.toggle_popup(about));
    }
    egui::popup::popup_below_widget(
        ui,
        about,
        &response,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(180.0);
            ui.strong(format!("HAZE v{}", ShimmerGranular::VERSION));
            ui.label(format!("Developed by {}", ShimmerGranular::VENDOR));
        },
    );
}

enum PresetAction {
    Browse,
    Step(isize),
}

/// Preset name between two arrows that step through the factory list.
fn preset_button(ui: &egui::Ui, area: egui::Rect, name: &str) -> Option<PresetAction> {
    const ARROW_WIDTH: f32 = 22.0;
    let colors = palette(ui.visuals().dark_mode);
    let width = area.width().min(178.0);
    let x = ui
        .ctx()
        .screen_rect()
        .center()
        .x
        .min(area.right() - width * 0.5)
        .max(area.left() + width * 0.5);
    let center = egui::pos2(x, area.center().y);
    let rect = egui::Rect::from_center_size(center, Vec2::new(width, 42.0));
    let response = ui
        .interact(rect, ui.id().with("presets"), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let painter = ui.painter_at(area);
    painter.rect_filled(rect.translate(Vec2::new(0.0, 2.0)), 5.0, colors.edge);
    painter.rect_filled(rect, 5.0, colors.well);
    painter.rect_stroke(
        rect,
        5.0,
        Stroke::new(
            1.0,
            if response.contains_pointer() || response.has_focus() {
                AMBER
            } else {
                colors.edge
            },
        ),
        StrokeKind::Inside,
    );

    // The arrows sit on top of the button, so they take the click first.
    let mut action = response.clicked().then_some(PresetAction::Browse);
    for (by, x) in [(-1, rect.left()), (1, rect.right() - ARROW_WIDTH)] {
        let zone = egui::Rect::from_min_size(
            egui::pos2(x, rect.top()),
            Vec2::new(ARROW_WIDTH, rect.height()),
        );
        let arrow = ui
            .interact(
                zone,
                ui.id().with(("preset step", by)),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(if by < 0 {
                "Previous preset"
            } else {
                "Next preset"
            });
        let tip = zone.center() + Vec2::new(3.0 * by as f32, 0.0);
        let back = -6.0 * by as f32;
        painter.add(egui::Shape::line(
            vec![tip + Vec2::new(back, -5.0), tip, tip + Vec2::new(back, 5.0)],
            Stroke::new(
                2.0,
                if arrow.hovered() {
                    CREAM
                } else {
                    AMBER.gamma_multiply(0.7)
                },
            ),
        ));
        if arrow.clicked() {
            action = Some(PresetAction::Step(by));
        }
    }

    let label = center - Vec2::new(0.0, 9.0);
    painter.text(
        label,
        egui::Align2::CENTER_CENTER,
        "PRESETS",
        egui::FontId::monospace(10.0),
        AMBER,
    );
    painter.add(egui::Shape::line(
        vec![
            label + Vec2::new(27.0, -2.0),
            label + Vec2::new(31.0, 2.0),
            label + Vec2::new(35.0, -2.0),
        ],
        Stroke::new(1.5, AMBER),
    ));
    painter.text(
        center + Vec2::new(0.0, 8.0),
        egui::Align2::CENTER_CENTER,
        name,
        egui::FontId::proportional(14.0),
        CREAM,
    );
    action
}

fn header(ui: &mut egui::Ui, p: &ShimmerParams, setter: &ParamSetter, state: &mut State) {
    let colors = palette(ui.visuals().dark_mode);
    ui.visuals_mut().selection.bg_fill = colors.sand;
    let old_height = ui.spacing().interact_size.y;
    ui.spacing_mut().interact_size.y = 56.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = old_height;
        let narrow = ui.available_width() < 708.0;
        let modes_width = if narrow { 172.0 } else { 228.0 };
        haze_icon(ui);
        ui.label(
            RichText::new("HAZE")
                .size(32.0)
                .strong()
                .color(colors.title),
        );
        if !narrow {
            ui.vertical(|ui| {
                ui.add_space(10.0);
                ui.label(
                    RichText::new("GRANULAR")
                        .monospace()
                        .size(10.0)
                        .color(colors.sand),
                );
                ui.label(
                    RichText::new("SHIMMER / 01")
                        .monospace()
                        .size(10.0)
                        .color(colors.text),
                );
            });
        }
        if theme::toggle(ui) {
            p.dark_theme
                .store(!ui.visuals().dark_mode, Ordering::Relaxed);
            ui.ctx().request_repaint();
        }
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(
                (ui.available_width() - modes_width - ui.spacing().item_spacing.x).max(0.0),
                if compact(ui) { 46.0 } else { 56.0 },
            ),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(rect);
        let density = p.grain_density.modulated_normalized_value();
        // The waves drift slowly at rest and swell with the output.
        let height = (9.0 + p.grain_size_ms.modulated_normalized_value() * 9.0)
            * (0.7 + 0.6 * state.levels.energy);
        let drift = state.levels.drift;
        for layer in 0..12 {
            let t = layer as f32 / 11.0;
            let points = (0..=96)
                .map(|i| {
                    let x = i as f32 / 96.0;
                    let window = (std::f32::consts::TAU * x).sin().abs();
                    let wave = (x * (10.0 + density * 16.0) - t * 3.5 - drift).sin();
                    let y = (t - 0.5) * 10.0 + window * (wave * height + (t - 0.5) * 9.0);
                    egui::pos2(rect.left() + x * rect.width(), rect.center().y + y)
                })
                .collect();
            painter.add(egui::Shape::line(
                points,
                Stroke::new(1.0, colors.copper.lerp_to_gamma(colors.sand, t)),
            ));
        }
        let browser = &mut state.browser;
        match preset_button(ui, rect, &browser.current_name(p)) {
            Some(PresetAction::Browse) => browser.open = true,
            Some(PresetAction::Step(by)) => browser.step(by, p, setter),
            None => {}
        }
        ui.vertical(|ui| {
            ui.set_width(modes_width);
            choices(
                ui,
                &p.shimmer_mode,
                setter,
                &[
                    ("Granular", ShimmerMode::Granular),
                    ("Smooth", ShimmerMode::Smooth),
                ],
            );
            dimmed(ui, p.shimmer_mode.value() == ShimmerMode::Smooth, |ui| {
                choices(
                    ui,
                    &p.pitch_mode,
                    setter,
                    &[
                        ("Classic", PitchMode::Classic),
                        ("Tuned", PitchMode::Tuned),
                        ("Orbit", PitchMode::Orbit),
                    ],
                );
            });
            let pitch = p.pitch_shift_semitones.value() as f64;
            let info = if p.shimmer_mode.value() == ShimmerMode::Smooth {
                "Smooth: Size / Pitch".to_string()
            } else {
                match p.pitch_mode.value() {
                    PitchMode::Classic => format!("Legacy   {:.2}x", 1.0 + 2f64.powf(pitch / 12.0)),
                    PitchMode::Tuned => format!("Single   {pitch:+.1} st"),
                    PitchMode::Orbit => ORBIT_OFFSETS
                        .map(|v| format!("{:+.1}", pitch + v))
                        .join(" / "),
                }
            };
            ui.label(
                RichText::new(info)
                    .monospace()
                    .size(11.0)
                    .color(colors.text),
            );
        });
    });
    ui.spacing_mut().interact_size.y = old_height;
}

fn dimmed(ui: &mut egui::Ui, dim: bool, content: impl FnOnce(&mut egui::Ui)) {
    ui.scope(|ui| {
        if dim {
            ui.multiply_opacity(INACTIVE_OPACITY);
        }
        content(ui);
    });
}

fn controls(
    ui: &mut egui::Ui,
    params: &ShimmerParams,
    setter: &ParamSetter,
    meters: &Meters,
    levels: &Levels,
) {
    let colors = palette(ui.visuals().dark_mode);
    let shimmer = params.shimmer_enabled.value();
    // Density, jitter, drift and the grain window only shape the granular engine.
    let grains = shimmer && params.shimmer_mode.value() == ShimmerMode::Granular;
    ui.add_space(4.0);
    ui.columns(4, |cols| {
        section(
            &mut cols[0],
            "GRAIN",
            colors.sand,
            Some((&params.shimmer_enabled, setter, "ON", "OFF")),
            |ui| {
                knob_row(ui, 2, |ui| {
                    ui.add(ParamKnob::new("Size", &params.grain_size_ms, setter).active(shimmer));
                    ui.add(
                        ParamKnob::new("Pitch", &params.pitch_shift_semitones, setter)
                            .bipolar()
                            .active(shimmer),
                    );
                });
                knob_row(ui, 2, |ui| {
                    ui.add(ParamKnob::new("Density", &params.grain_density, setter).active(grains));
                    ui.add(
                        ParamKnob::new("Pos Jit", &params.position_jitter, setter).active(grains),
                    );
                });
                ui.add_space(4.0);
                dimmed(ui, !shimmer, |ui| {
                    pitch_choices(ui, &params.pitch_shift_semitones, setter);
                });
            },
        );

        section(&mut cols[1], "TAIL", colors.copper, None, |ui| {
            knob_row(ui, 2, |ui| {
                ui.add(ParamKnob::new("Time", &params.tail_time_ms, setter));
                ui.add(ParamKnob::new("Feedback", &params.tail_feedback, setter));
            });
            knob_row(ui, 2, |ui| {
                ui.add(ParamKnob::new("Diffusion", &params.tail_diffusion, setter));
                ui.add(ParamKnob::new("Mod", &params.tail_modulation_ms, setter));
            });
            ui.add_space(4.0);
            let seconds = decay_seconds(params.tail_time_ms.value(), params.tail_feedback.value());
            graphs::tail_decay(ui, seconds);
        });

        section(&mut cols[2], "TONE", colors.gold, None, |ui| {
            knob_row(ui, 2, |ui| {
                ui.add(ParamKnob::new("HPF", &params.tail_hpf, setter));
                ui.add(ParamKnob::new("LPF", &params.tail_lpf, setter));
            });
            knob_row(ui, 2, |ui| {
                ui.add(ParamKnob::new("Drift", &params.pitch_jitter, setter).active(grains));
                ui.add(ParamKnob::new("Spread", &params.tone_spread, setter));
            });
            ui.add_space(4.0);
            graphs::tone_response(ui, params.tail_hpf.value(), params.tail_lpf.value());
        });

        section(&mut cols[3], "OUTPUT", colors.sand, None, |ui| {
            knob_row(ui, 2, |ui| {
                ui.add(ParamKnob::new("Dry/Wet", &params.dry_wet, setter));
                ui.add(ParamKnob::new("Gain", &params.output_gain, setter));
            });
            knob_row(ui, 2, |ui| {
                ui.add(ParamKnob::new("Width", &params.output_width, setter).bipolar());
                ui.add(ParamKnob::new("Tail Mix", &params.tail_mix, setter).active(shimmer));
            });
            ui.add_space(4.0);
            graphs::output_meter(ui, levels);
        });
    });

    ui.add_space(6.0);

    // Bottom row: GRAIN DELAY (left) + ENV (right).
    ui.columns(2, |cols| {
        section(
            &mut cols[0],
            "GRAIN DELAY",
            colors.gold,
            Some((&params.grain_delay_sync, setter, "SYNC", "FREE")),
            |ui| {
                if !shimmer {
                    ui.multiply_opacity(INACTIVE_OPACITY);
                }
                let sync_on = params.grain_delay_sync.value();
                knob_row(ui, 4, |ui| {
                    if sync_on {
                        ui.add(ParamKnob::new(
                            "Division",
                            &params.grain_delay_division,
                            setter,
                        ));
                    } else {
                        ui.add(ParamKnob::new("Time", &params.grain_delay_time_ms, setter));
                    }
                    ui.add(ParamKnob::new(
                        "Feedback",
                        &params.grain_delay_feedback,
                        setter,
                    ));
                    ui.add(ParamKnob::new("Regen", &params.regen, setter));
                    ui.add(ParamKnob::new("Mix", &params.gd_mix, setter));
                });
                knob_row(ui, 4, |ui| {
                    ui.add(ParamKnob::new("Detune", &params.gd_detune, setter));
                    ui.add(ParamKnob::new("Duck", &params.gd_duck, setter));
                    ui.add(ParamKnob::new("HPF", &params.gd_hpf, setter));
                    ui.add(ParamKnob::new("LPF", &params.gd_lpf, setter));
                });
                ui.add_space(4.0);
                choices(
                    ui,
                    &params.grain_delay_mode,
                    setter,
                    &[("Stereo", 0), ("Ping Pong", 1), ("Mid/Side", 2)],
                );
            },
        );

        // Right column: ENV CURVE on top, ENV SHAPE below (no separate container).
        let shape = EnvelopeShape {
            attack: params.env_attack.value(),
            hold: params.env_hold.value(),
            attack_curve: params.env_attack_curve.value(),
            release_curve: params.env_release_curve.value(),
        };
        section(&mut cols[1], "ENV CURVE", colors.copper, None, |ui| {
            if !grains {
                ui.multiply_opacity(INACTIVE_OPACITY);
            }
            let shown = if levels.running() { usize::MAX } else { 0 };
            let height = if compact(ui) { 62.0 } else { 78.0 };
            graphs::envelope_curve(ui, shape, height, meters.grain_phases().take(shown));
            ui.add_space(4.0);
            knob_row(ui, 4, |ui| {
                ui.add(ParamKnob::new("Atk", &params.env_attack, setter));
                ui.add(ParamKnob::new("Atk Crv", &params.env_attack_curve, setter).bipolar());
                ui.add(ParamKnob::new("Hold", &params.env_hold, setter));
                ui.add(ParamKnob::new("Rel Crv", &params.env_release_curve, setter).bipolar());
            });
            ui.add_space(4.0);
            envelope_presets(ui, params, setter, shape);
        });
    });
}

fn button(ui: &mut egui::Ui, label: &str, active: bool, width: f32) -> bool {
    let colors = palette(ui.visuals().dark_mode);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 22.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let painter = ui.painter_at(rect);
    let shadow = rect.translate(Vec2::new(0.0, 2.0));
    painter.rect_filled(shadow, 2.0, colors.shadow);
    let face = if active {
        colors.active
    } else if response.hovered() {
        colors.hover
    } else {
        colors.button
    };
    painter.rect_filled(rect, 2.0, face);
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0, colors.edge), StrokeKind::Inside);
    painter.line_segment(
        [
            rect.left_top() + Vec2::new(2.0, 2.0),
            rect.right_top() + Vec2::new(-2.0, 2.0),
        ],
        Stroke::new(
            1.0,
            if active {
                colors.gold
            } else {
                colors.highlight
            },
        ),
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(10.0),
        if active {
            Color32::from_rgb(250, 236, 204)
        } else {
            colors.title
        },
    );
    response.clicked()
}

fn toggle_switch(ui: &mut egui::Ui, enabled: bool, label: &str) -> bool {
    let colors = palette(ui.visuals().dark_mode);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(55.0, 22.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let painter = ui.painter_at(rect);
    painter.text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::monospace(9.0),
        colors.text,
    );
    let well = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 21.0, rect.top() + 2.0),
        Vec2::new(19.0, 18.0),
    );
    painter.rect_filled(well, 3.0, colors.well);
    painter.rect_stroke(well, 3.0, Stroke::new(1.0, colors.edge), StrokeKind::Inside);
    let lever = egui::pos2(
        well.center().x,
        if enabled {
            well.top() + 5.0
        } else {
            well.bottom() - 5.0
        },
    );
    painter.circle_filled(well.center(), 3.5, Color32::from_rgb(116, 105, 82));
    painter.line_segment(
        [well.center(), lever],
        Stroke::new(3.0, Color32::from_rgb(211, 194, 151)),
    );
    painter.circle_filled(lever, 3.0, Color32::from_rgb(244, 232, 199));
    response.clicked()
}

fn set<P: Param>(setter: &ParamSetter, p: &P, value: P::Plain) {
    setter.begin_set_parameter(p);
    setter.set_parameter(p, value);
    setter.end_set_parameter(p);
}

fn choices<P: Param<Plain: Copy>>(
    ui: &mut egui::Ui,
    p: &P,
    setter: &ParamSetter,
    items: &[(&str, P::Plain)],
) {
    let current = p.modulated_plain_value();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let width = ((ui.available_width() + 2.0) / items.len() as f32).floor() - 2.0;
        for &(label, value) in items {
            let selected = current == value;
            if button(ui, label, selected, width) && !selected {
                set(setter, p, value);
            }
        }
    });
}

const PITCHES: [(&str, f32); 5] = [
    ("-12", -12.0),
    ("-6", -6.0),
    ("0", 0.0),
    ("+6", 6.0),
    ("+12", 12.0),
];

fn pitch_index(pitch: f32) -> Option<usize> {
    PITCHES
        .iter()
        .position(|&(_, v)| (pitch - v).abs() < 0.0001)
}

fn pitch_choices(ui: &mut egui::Ui, p: &nih_plug::prelude::FloatParam, setter: &ParamSetter) {
    let pitch = p.value();
    let active = pitch_index(pitch);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let extra = if active.is_none() { 34.0 } else { 0.0 };
        let width = ((ui.available_width() + 2.0 - extra) / PITCHES.len() as f32).floor() - 2.0;
        for (i, (label, value)) in PITCHES.into_iter().enumerate() {
            if button(ui, label, active == Some(i), width) && active != Some(i) {
                set(setter, p, value);
            }
        }
        if active.is_none() {
            button(ui, &format!("{pitch:+.1}"), true, extra - 2.0);
        }
    });
}

fn section(
    ui: &mut egui::Ui,
    title: &str,
    accent: Color32,
    toggle: Option<(&BoolParam, &ParamSetter, &str, &str)>,
    content: impl FnOnce(&mut egui::Ui),
) {
    let colors = palette(ui.visuals().dark_mode);
    egui::Frame::group(ui.style())
        .fill(colors.panel)
        .stroke(Stroke::new(1.0, colors.edge))
        .inner_margin(if compact(ui) { 5 } else { 8 })
        .corner_radius(2)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(if compact(ui) { 200.0 } else { 232.0 });
            ui.visuals_mut().selection.bg_fill = accent;
            ui.horizontal(|ui| {
                ui.set_height(22.0);
                ui.label(RichText::new(title).strong().color(accent).size(13.0));
                if let Some((p, setter, on, off)) = toggle {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let enabled = p.value();
                        if toggle_switch(ui, enabled, if enabled { on } else { off }) {
                            set(setter, p, !enabled);
                        }
                    });
                }
            });
            ui.add_space(4.0);
            content(ui);
        });
}

fn knob_row(ui: &mut egui::Ui, count: usize, content: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.spacing_mut().interact_size.x =
            ((ui.available_width() + 2.0) / count as f32).floor() - 2.0;
        content(ui);
    });
}
const ENVELOPES: [(&str, f32, f32, f32, f32); 4] = [
    ("Hann", 0.5, 0.0, 0.0, 0.0),
    ("Tukey", 0.15, 0.7, 0.0, 0.0),
    ("Smooth", 0.4, 0.1, -0.5, 0.5),
    ("Perc", 0.01, 0.0, 0.0, 0.7),
];

fn envelope_index(shape: EnvelopeShape) -> Option<usize> {
    ENVELOPES.iter().position(|&(_, a, h, ac, rc)| {
        (shape.attack - a).abs() < 0.01
            && (shape.hold - h).abs() < 0.01
            && (shape.attack_curve - ac).abs() < 0.01
            && (shape.release_curve - rc).abs() < 0.01
    })
}

fn envelope_presets(
    ui: &mut egui::Ui,
    params: &ShimmerParams,
    setter: &ParamSetter,
    shape: EnvelopeShape,
) {
    let active = envelope_index(shape);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let count = ENVELOPES.len() + usize::from(active.is_none());
        let width = (ui.available_width() + 2.0) / count as f32 - 2.0;
        for (i, (label, a, h, ac, rc)) in ENVELOPES.into_iter().enumerate() {
            if button(ui, label, active == Some(i), width) && active != Some(i) {
                set(setter, &params.env_attack, a);
                set(setter, &params.env_hold, h);
                set(setter, &params.env_attack_curve, ac);
                set(setter, &params.env_release_curve, rc);
            }
        }
        if active.is_none() {
            button(ui, "Custom", true, width);
        }
    });
}

#[cfg(test)]
mod selection_tests {
    use super::*;

    #[test]
    fn pitch_selection_tolerates_rounding_and_detects_custom_intervals() {
        for (i, (_, pitch)) in PITCHES.into_iter().enumerate() {
            assert_eq!(pitch_index(pitch + 0.00001), Some(i));
        }
        assert_eq!(pitch_index(7.0), None);
        assert_eq!(pitch_index(-19.0), None);
    }

    #[test]
    fn envelope_selection_distinguishes_tin_roof_from_templates() {
        for (i, (_, attack, hold, attack_curve, release_curve)) in ENVELOPES.into_iter().enumerate()
        {
            let shape = EnvelopeShape {
                attack,
                hold,
                attack_curve,
                release_curve,
            };
            assert_eq!(envelope_index(shape), Some(i));
        }
        let tin_roof = EnvelopeShape {
            attack: 0.03,
            hold: 0.28,
            attack_curve: 0.0,
            release_curve: -0.7,
        };
        assert_eq!(envelope_index(tin_roof), None);
    }
}
