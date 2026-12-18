use nih_plug::context::gui::ParamSetter;
use nih_plug::prelude::Param;
use nih_plug_egui::egui::{
    self, Align2, Color32, FontId, Pos2, Response, Sense, Stroke, Ui, Vec2, Widget,
};
use std::f32::consts::PI;

const ARC_START: f32 = 3.0 * PI / 4.0;
const ARC_SWEEP: f32 = 1.5 * PI;

pub struct ParamKnob<'a, P: Param> {
    param: &'a P,
    setter: &'a ParamSetter<'a>,
    label: &'a str,
}

impl<'a, P: Param> ParamKnob<'a, P> {
    pub fn new(label: &'a str, param: &'a P, setter: &'a ParamSetter<'a>) -> Self {
        Self {
            param,
            setter,
            label,
        }
    }
}

impl<'a, P: Param> Widget for ParamKnob<'a, P> {
    fn ui(self, ui: &mut Ui) -> Response {
        let diameter = if super::compact(ui) { 34.0 } else { 50.0 };
        let desired = Vec2::new(ui.spacing().interact_size.x, diameter + 32.0);
        let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click_and_drag());

        let mut normalized = self.param.modulated_normalized_value();

        let steps = self.param.step_count().unwrap_or(0);

        let discrete_sensitivity = if steps > 0 { 1.0 / steps as f32 } else { 0.0 };

        if response.drag_started() {
            self.setter.begin_set_parameter(self.param);
        }
        if response.dragged() {
            let dy = response.drag_delta().y;
            let sensitivity = if steps > 0 {
                discrete_sensitivity
            } else if ui.input(|i| i.modifiers.shift) {
                0.0008
            } else {
                0.005
            };
            normalized = (normalized - dy * sensitivity).clamp(0.0, 1.0);
            self.setter.set_parameter_normalized(self.param, normalized);
            response.mark_changed();
        }
        if response.drag_stopped() {
            self.setter.end_set_parameter(self.param);
        }

        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if response.hovered() && scroll != 0.0 {
            let sensitivity = if steps > 0 {
                discrete_sensitivity
            } else if ui.input(|i| i.modifiers.shift) {
                0.0001
            } else {
                0.0005
            };
            self.setter.begin_set_parameter(self.param);
            normalized = (normalized + scroll * sensitivity).clamp(0.0, 1.0);
            self.setter.set_parameter_normalized(self.param, normalized);
            self.setter.end_set_parameter(self.param);
            response.mark_changed();
        }

        if response.double_clicked() {
            self.setter.begin_set_parameter(self.param);
            self.setter
                .set_parameter_normalized(self.param, self.param.default_normalized_value());
            self.setter.end_set_parameter(self.param);
        }

        let colors = super::palette(ui.visuals().dark_mode);
        let painter = ui.painter_at(rect);
        let center = Pos2::new(rect.center().x, rect.min.y + 16.0 + diameter * 0.5);
        let radius = diameter * 0.5;

        painter.text(
            Pos2::new(rect.center().x, rect.min.y + 9.0),
            Align2::CENTER_CENTER,
            self.label,
            FontId::proportional(11.0),
            colors.text,
        );

        // Engraved scale and a layered bakelite knob.
        for tick in 0..=10 {
            let angle = ARC_START + ARC_SWEEP * tick as f32 / 10.0;
            let point = |r: f32| Pos2::new(center.x + r * angle.cos(), center.y + r * angle.sin());
            painter.line_segment(
                [point(radius * 0.82), point(radius * 0.95)],
                Stroke::new(if tick % 5 == 0 { 1.5 } else { 1.0 }, colors.ticks),
            );
        }
        let value_angle = ARC_START + ARC_SWEEP * normalized;
        painter.circle_filled(
            center + Vec2::new(1.0, 2.0),
            radius * 0.72,
            colors.knob_shadow,
        );
        painter.circle_filled(center, radius * 0.72, colors.knob);
        painter.circle_stroke(center, radius * 0.72, Stroke::new(1.0, colors.well));
        painter.circle_filled(center - Vec2::new(1.0, 1.0), radius * 0.56, colors.cap);
        painter.circle_stroke(
            center - Vec2::new(1.0, 1.0),
            radius * 0.54,
            Stroke::new(1.0, colors.edge),
        );
        let inner = Pos2::new(
            center.x + radius * 0.24 * value_angle.cos(),
            center.y + radius * 0.24 * value_angle.sin(),
        );
        let outer = Pos2::new(
            center.x + radius * 0.62 * value_angle.cos(),
            center.y + radius * 0.62 * value_angle.sin(),
        );
        painter.line_segment(
            [inner, outer],
            Stroke::new(2.0, Color32::from_rgb(239, 220, 170)),
        );

        let value_str = self
            .param
            .normalized_value_to_string(self.param.modulated_normalized_value(), true);
        painter.text(
            Pos2::new(rect.center().x, rect.max.y - 7.0),
            Align2::CENTER_CENTER,
            value_str,
            FontId::proportional(11.0),
            ui.visuals().selection.bg_fill,
        );

        response.on_hover_cursor(egui::CursorIcon::ResizeVertical)
    }
}
