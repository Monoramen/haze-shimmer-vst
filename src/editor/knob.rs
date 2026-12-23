use nih_plug::context::gui::ParamSetter;
use nih_plug::prelude::Param;
use nih_plug_egui::egui::{
    self, Align2, Color32, FontId, Pos2, Response, Sense, Stroke, Ui, Vec2, Widget,
};
use std::f32::consts::PI;

const ARC_START: f32 = 3.0 * PI / 4.0;
const ARC_SWEEP: f32 = 1.5 * PI;

/// Vertical travel for the full range of a continuous parameter.
const DRAG_RANGE: f32 = 200.0;
const SCROLL_RANGE: f32 = 2000.0;
/// Travel per step of a stepped parameter; one wheel notch is about 40 points.
const DRAG_PER_STEP: f32 = 12.0;
const SCROLL_PER_STEP: f32 = 40.0;
const FINE: f32 = 0.16;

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
            self.setter.begin_set_parameter(self.param);
            self.set(self.param.default_normalized_value());
            self.setter.end_set_parameter(self.param);
        }
    }

    fn paint(&self, ui: &Ui, rect: egui::Rect, diameter: f32, response: &Response) {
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
        self.paint(ui, rect, diameter, &response);
        response.on_hover_cursor(egui::CursorIcon::ResizeVertical)
    }
}
