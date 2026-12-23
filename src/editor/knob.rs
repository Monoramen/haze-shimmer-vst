use nih_plug::context::gui::ParamSetter;
use nih_plug::prelude::Param;
use nih_plug_egui::egui::text::{CCursor, CCursorRange};
use nih_plug_egui::egui::text_edit::TextEditState;
use nih_plug_egui::egui::{
    self, Align2, Color32, FontId, Pos2, Response, Sense, Stroke, Ui, Vec2, Widget,
};
use std::f32::consts::PI;

use super::keyboard::Focus;

const ARC_START: f32 = 3.0 * PI / 4.0;
const ARC_SWEEP: f32 = 1.5 * PI;

/// Vertical travel for the full range of a continuous parameter.
const DRAG_RANGE: f32 = 200.0;
const SCROLL_RANGE: f32 = 2000.0;
/// Travel per step of a stepped parameter; one wheel notch is about 40 points.
const DRAG_PER_STEP: f32 = 12.0;
const SCROLL_PER_STEP: f32 = 40.0;
const FINE: f32 = 0.16;
/// Height of the value readout, which turns into a text field when clicked.
const VALUE_HEIGHT: f32 = 15.0;

/// A value being typed.
#[derive(Clone)]
struct Entry {
    text: String,
    original: String,
    focus: Focus,
}

/// Reads a typed value; the unit is optional and a decimal comma is accepted.
fn parse_value<P: Param>(param: &P, text: &str) -> Option<f32> {
    let text = text.trim().replace(',', ".");
    let unit = param.unit().trim();
    let number = text
        .len()
        .checked_sub(unit.len())
        .filter(|&at| text.is_char_boundary(at) && text[at..].eq_ignore_ascii_case(unit))
        .map_or(text.as_str(), |at| text[..at].trim_end());
    param
        .string_to_normalized_value(number)
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, 1.0))
}

pub struct ParamKnob<'a, P: Param> {
    param: &'a P,
    setter: &'a ParamSetter<'a>,
    label: &'a str,
    bipolar: bool,
    active: bool,
}

impl<'a, P: Param> ParamKnob<'a, P> {
    pub fn new(label: &'a str, param: &'a P, setter: &'a ParamSetter<'a>) -> Self {
        Self {
            param,
            setter,
            label,
            bipolar: false,
            active: true,
        }
    }

    /// The value ring grows from the centre instead of the left end.
    pub fn bipolar(mut self) -> Self {
        self.bipolar = true;
        self
    }

    /// Inactive knobs are dimmed: they still work, but nothing listens to them right now.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    fn set(&self, normalized: f32) {
        self.setter.set_parameter_normalized(self.param, normalized);
    }

    fn handle_input(&self, ui: &Ui, response: &mut Response) {
        if response.drag_started() {
            self.setter.begin_set_parameter(self.param);
        }

        let (scroll, fine) = ui.input(|i| {
            // Holding Shift turns the wheel sideways.
            let delta = i.smooth_scroll_delta;
            (delta.x + delta.y, i.modifiers.shift)
        });
        let scroll = if response.hovered() && !response.dragged() {
            scroll
        } else {
            0.0
        };
        let drag = if response.dragged() {
            -response.drag_delta().y
        } else {
            0.0
        };
        if drag != 0.0 || scroll != 0.0 {
            let steps = self.param.step_count().unwrap_or(0) as f32;
            let travel = if steps > 0.0 {
                (drag / DRAG_PER_STEP + scroll / SCROLL_PER_STEP) / steps
            } else {
                (drag / DRAG_RANGE + scroll / SCROLL_RANGE) * if fine { FINE } else { 1.0 }
            };
            // A stepped parameter snaps, so the movement between two steps is kept here.
            let current = self.param.unmodulated_normalized_value();
            let position = ui
                .data(|d| d.get_temp::<f32>(response.id))
                .filter(|kept| (kept - current).abs() * steps <= 0.5 + 1e-3 && steps > 0.0)
                .unwrap_or(current);
            let position = (position + travel).clamp(0.0, 1.0);
            ui.data_mut(|d| d.insert_temp(response.id, position));

            if scroll != 0.0 {
                self.setter.begin_set_parameter(self.param);
            }
            self.set(position);
            if scroll != 0.0 {
                self.setter.end_set_parameter(self.param);
            }
            response.mark_changed();
        }

        if response.drag_stopped() {
            self.setter.end_set_parameter(self.param);
        }
        if response.double_clicked() {
            self.set_once(self.param.default_normalized_value());
        }
    }

    fn set_once(&self, normalized: f32) {
        self.setter.begin_set_parameter(self.param);
        self.set(normalized);
        self.setter.end_set_parameter(self.param);
    }

    /// Text field over the value readout. Enter or a click elsewhere applies the value, Escape
    /// cancels, and text that is not a value is ignored. Returns whether the field is shown.
    fn edit_value(&self, ui: &mut Ui, rect: egui::Rect, response: &mut Response) -> bool {
        // Knobs can swap places (Division/Time), so the position alone does not identify one.
        let id = response.id.with(self.param.name());
        let open = ui.data(|d| d.get_temp::<Entry>(id));
        let opening = open.is_none();
        let clicked = response.clicked()
            && response
                .interact_pointer_pos()
                .is_some_and(|pos| rect.contains(pos));
        if opening && !clicked {
            // Keeps the ids of the following knobs the same with and without the field.
            ui.skip_ahead_auto_ids(1);
            return false;
        }
        let mut entry = open.unwrap_or_else(|| {
            let value = self.param.unmodulated_normalized_value();
            let text = self.param.normalized_value_to_string(value, false);
            Entry {
                original: text.clone(),
                text,
                focus: Focus::take(),
            }
        });

        let edit_id = id.with("edit");
        if opening {
            let mut state = TextEditState::default();
            state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(0),
                CCursor::new(entry.text.chars().count()),
            )));
            state.store(ui.ctx(), edit_id);
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        let edit = egui::TextEdit::singleline(&mut entry.text)
            .id(edit_id)
            .font(FontId::proportional(11.0))
            .text_color(super::CREAM)
            .background_color(super::INK)
            .horizontal_align(egui::Align::Center)
            .margin(egui::Margin::symmetric(2, 0))
            .desired_width(rect.width() - 4.0)
            .show(&mut child)
            .response;
        if opening {
            edit.request_focus();
        }

        if edit.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, entry));
        } else {
            ui.data_mut(|d| d.remove::<Entry>(id));
            entry.focus.release();
            let cancelled = ui.input(|i| i.key_pressed(egui::Key::Escape));
            // Untouched text is rounded, so applying it would shift the value.
            if !cancelled
                && entry.text != entry.original
                && let Some(value) = parse_value(self.param, &entry.text)
            {
                self.set_once(value);
                response.mark_changed();
            }
        }
        true
    }

    fn paint(&self, ui: &Ui, rect: egui::Rect, diameter: f32, response: &Response, editing: bool) {
        let value = self.param.modulated_normalized_value();
        let colors = super::palette(ui.visuals().dark_mode);
        let accent = ui.visuals().selection.bg_fill;
        let hot = response.hovered() || response.dragged();
        let mut painter = ui.painter_at(rect);
        if !self.active {
            painter.multiply_opacity(super::INACTIVE_OPACITY);
        }
        let center = Pos2::new(rect.center().x, rect.min.y + 16.0 + diameter * 0.5);
        let radius = diameter * 0.5;
        let angle = |t: f32| ARC_START + ARC_SWEEP * t;
        let point = |t: f32, r: f32| center + Vec2::angled(angle(t)) * radius * r;

        painter.text(
            Pos2::new(rect.center().x, rect.min.y + 9.0),
            Align2::CENTER_CENTER,
            self.label,
            FontId::proportional(11.0),
            if hot { colors.title } else { colors.text },
        );

        // Engraved scale, then the ring that shows the value at a glance.
        for tick in 0..=10 {
            let t = tick as f32 / 10.0;
            let (length, width) = if tick % 5 == 0 {
                (1.06, 1.5)
            } else {
                (1.0, 1.0)
            };
            painter.line_segment(
                [point(t, 0.93), point(t, length)],
                Stroke::new(width, colors.ticks),
            );
        }
        let arc = |from: f32, to: f32, stroke: Stroke| {
            let count = ((to - from).abs() * 48.0).ceil().max(1.0) as usize;
            let points = (0..=count)
                .map(|i| point(from + (to - from) * i as f32 / count as f32, 0.83))
                .collect();
            painter.add(egui::Shape::line(points, stroke));
        };
        arc(0.0, 1.0, Stroke::new(2.5, colors.track));
        let origin = if self.bipolar { 0.5 } else { 0.0 };
        if (value - origin).abs() > 1e-3 {
            arc(origin, value, Stroke::new(2.5, accent));
        }

        // Layered bakelite cap.
        painter.circle_filled(
            center + Vec2::new(1.0, 2.0),
            radius * 0.7,
            colors.knob_shadow,
        );
        painter.circle_filled(center, radius * 0.7, colors.knob);
        let cap = center - Vec2::new(1.0, 1.0);
        painter.circle_filled(
            cap,
            radius * 0.55,
            if hot {
                colors.cap.lerp_to_gamma(super::CREAM, 0.12)
            } else {
                colors.cap
            },
        );
        painter.circle_stroke(cap, radius * 0.53, Stroke::new(1.0, colors.edge));
        painter.line_segment(
            [point(value, 0.24), point(value, 0.61)],
            Stroke::new(2.0, Color32::from_rgb(239, 220, 170)),
        );

        if editing {
            return;
        }
        painter.text(
            Pos2::new(rect.center().x, rect.max.y - 7.0),
            Align2::CENTER_CENTER,
            self.param.normalized_value_to_string(value, true),
            FontId::proportional(11.0),
            accent,
        );
    }
}

impl<P: Param> Widget for ParamKnob<'_, P> {
    fn ui(self, ui: &mut Ui) -> Response {
        let diameter = if super::compact(ui) { 34.0 } else { 50.0 };
        let desired = Vec2::new(ui.spacing().interact_size.x, diameter + 32.0);
        let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click_and_drag());
        self.handle_input(ui, &mut response);
        let value_rect = rect.with_min_y(rect.max.y - VALUE_HEIGHT);
        let editing = self.edit_value(ui, value_rect, &mut response);
        self.paint(ui, rect, diameter, &response, editing);
        let over_value = response
            .hover_pos()
            .is_some_and(|pos| value_rect.contains(pos));
        response.on_hover_cursor(if over_value {
            egui::CursorIcon::Text
        } else {
            egui::CursorIcon::ResizeVertical
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::ShimmerParams;
    use nih_plug::prelude::{GuiContext, ParamPtr, PluginApi, PluginState};
    use std::sync::Mutex;

    #[derive(Default)]
    struct Host(Mutex<Vec<f32>>);

    impl GuiContext for Host {
        fn plugin_api(&self) -> PluginApi {
            PluginApi::Standalone
        }
        fn request_resize(&self) -> bool {
            false
        }
        unsafe fn raw_begin_set_parameter(&self, _: ParamPtr) {}
        unsafe fn raw_set_parameter_normalized(&self, _: ParamPtr, normalized: f32) {
            self.0.lock().unwrap().push(normalized);
        }
        unsafe fn raw_end_set_parameter(&self, _: ParamPtr) {}
        fn get_state(&self) -> PluginState {
            unimplemented!()
        }
        fn set_state(&self, _: PluginState) {}
    }

    /// Clicks the readout, types `text` if any, presses `key` and returns the values that were set.
    fn type_value(text: Option<&str>, key: egui::Key) -> Vec<f32> {
        let host = Host::default();
        let params = ShimmerParams::default();
        let ctx = egui::Context::default();
        let readout = std::cell::Cell::new(Pos2::ZERO);
        let frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::splat(300.0))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let setter = ParamSetter::new(&host);
                    let knob = ui.add(ParamKnob::new("HPF", &params.tail_hpf, &setter));
                    readout.set(knob.rect.center_bottom() - Vec2::new(0.0, 6.0));
                });
            });
        };
        let button = |pressed| egui::Event::PointerButton {
            pos: readout.get(),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(vec![]);
        frame(vec![egui::Event::PointerMoved(readout.get())]);
        frame(vec![button(true)]);
        frame(vec![button(false)]);
        if let Some(text) = text {
            frame(vec![egui::Event::Text(text.to_string())]);
        }
        frame(vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }]);
        frame(vec![]);
        host.0.into_inner().unwrap()
    }

    #[test]
    fn typed_value_replaces_the_old_one_on_enter() {
        let params = ShimmerParams::default();
        let expected = params.tail_hpf.preview_normalized(250.0);
        assert_eq!(type_value(Some("250"), egui::Key::Enter), [expected]);
    }

    #[test]
    fn escape_invalid_and_untouched_text_change_nothing() {
        assert!(type_value(Some("250"), egui::Key::Escape).is_empty());
        assert!(type_value(Some("abc"), egui::Key::Enter).is_empty());
        assert!(type_value(None, egui::Key::Enter).is_empty());
    }

    #[test]
    fn parses_units_commas_and_named_values() {
        let p = ShimmerParams::default();
        let near = |value: Option<f32>, plain: f32, param: &nih_plug::prelude::FloatParam| {
            let plain = param.preview_normalized(plain);
            assert!(
                (value.unwrap() - plain).abs() < 1e-4,
                "{value:?} vs {plain}"
            );
        };
        near(parse_value(&p.tail_hpf, "250hz"), 250.0, &p.tail_hpf);
        near(parse_value(&p.tail_hpf, "99999 Hz"), 500.0, &p.tail_hpf);
        near(
            parse_value(&p.tail_modulation_ms, "1,5"),
            1.5,
            &p.tail_modulation_ms,
        );
        near(parse_value(&p.dry_wet, "35 %"), 0.35, &p.dry_wet);
        near(parse_value(&p.output_width, "150"), 1.5, &p.output_width);
        near(
            parse_value(&p.output_gain, "-6 dB"),
            0.501_187,
            &p.output_gain,
        );
        near(
            parse_value(&p.env_attack_curve, "Log 0.5"),
            -0.5,
            &p.env_attack_curve,
        );
        near(
            parse_value(&p.env_attack_curve, "lin"),
            0.0,
            &p.env_attack_curve,
        );
        assert_eq!(parse_value(&p.tail_hpf, "nan"), None);
        assert_eq!(parse_value(&p.tail_hpf, ""), None);

        for step in 0..14 {
            let value = p.grain_delay_division.preview_normalized(step);
            let name = p
                .grain_delay_division
                .normalized_value_to_string(value, true);
            assert_eq!(parse_value(&p.grain_delay_division, &name), Some(value));
        }
    }
}
