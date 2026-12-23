//! Small live displays: output meter, tail decay, filter response and the grain window.

use nih_plug::prelude::util::gain_to_db;
use nih_plug_egui::egui::{self, Align2, Color32, FontId, Rect, Shape, Stroke, StrokeKind, Vec2};

use super::theme::palette;
use super::{AMBER, CREAM, INK};
use crate::dsp::envelope::{Envelope, EnvelopeShape};
use crate::meters::Meters;

const STRIP_HEIGHT: f32 = 24.0;
const FLOOR_DB: f32 = -48.0;
const CEILING_DB: f32 = 6.0;
const FALL_DB_PER_SECOND: f32 = 30.0;
const HOLD_SECONDS: f32 = 1.2;

/// Editor-side ballistics of what the audio thread publishes.
pub struct Levels {
    level_db: [f32; 2],
    hold_db: [f32; 2],
    hold_age: [f32; 2],
    /// Slow 0..1 loudness that drives the header waves.
    pub energy: f32,
    /// Travel of the header waves.
    pub drift: f32,
    blocks: u32,
    silent_for: f32,
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            level_db: [FLOOR_DB; 2],
            hold_db: [FLOOR_DB; 2],
            hold_age: [0.0; 2],
            energy: 0.0,
            drift: 0.0,
            blocks: 0,
            silent_for: f32::MAX,
        }
    }
}

impl Levels {
    pub fn update(&mut self, meters: &Meters, dt: f32) {
        let fall = FALL_DB_PER_SECOND * dt;
        for (ch, peak) in meters.take_peak().into_iter().enumerate() {
            let db = gain_to_db(peak).max(FLOOR_DB);
            self.level_db[ch] = (self.level_db[ch] - fall).max(db);
            self.hold_age[ch] += dt;
            if db >= self.hold_db[ch] {
                self.hold_db[ch] = db;
                self.hold_age[ch] = 0.0;
            } else if self.hold_age[ch] > HOLD_SECONDS {
                self.hold_db[ch] = (self.hold_db[ch] - fall).max(self.level_db[ch]);
            }
        }

        let loudest = self.level_db[0].max(self.level_db[1]);
        let target = ((loudest - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0);
        self.energy += (target - self.energy) * (dt * 6.0).min(1.0);
        self.drift = (self.drift + dt * (0.25 + 1.5 * self.energy)) % std::f32::consts::TAU;

        let blocks = meters.blocks();
        self.silent_for = if blocks == self.blocks {
            self.silent_for + dt
        } else {
            0.0
        };
        self.blocks = blocks;
    }

    /// False once the host has stopped processing, when the published grains are stale.
    pub fn running(&self) -> bool {
        self.silent_for < 0.25
    }
}

/// Recessed strip shared by the displays under the knobs; returns the area to draw in.
fn strip(ui: &mut egui::Ui) -> (egui::Painter, Rect) {
    let colors = palette(ui.visuals().dark_mode);
    let size = Vec2::new(ui.available_width(), STRIP_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, colors.graph);
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0, colors.edge), StrokeKind::Inside);
    (painter, rect.shrink2(Vec2::new(6.0, 4.0)))
}

/// Fills the area between a curve and the baseline below it.
fn fill_below(painter: &egui::Painter, points: &[egui::Pos2], bottom: f32, fill: Color32) {
    let mut mesh = egui::Mesh::default();
    for (i, point) in points.iter().enumerate() {
        mesh.colored_vertex(*point, fill);
        mesh.colored_vertex(egui::pos2(point.x, bottom), fill);
        if i > 0 {
            let k = 2 * i as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Two segmented bars, left above right, with the held peak in dB.
pub fn output_meter(ui: &mut egui::Ui, levels: &Levels) {
    let colors = palette(ui.visuals().dark_mode);
    let (painter, area) = strip(ui);
    let peak = levels.hold_db[0].max(levels.hold_db[1]);
    let text = if peak <= FLOOR_DB {
        "-inf".to_owned()
    } else {
        format!("{peak:+.1}")
    };
    painter.text(
        area.right_center(),
        Align2::RIGHT_CENTER,
        text,
        FontId::monospace(9.0),
        if peak > 0.0 { colors.clip } else { AMBER },
    );

    const STEP: f32 = 4.0;
    let segments = ((area.width() - 32.0) / STEP).floor().max(1.0);
    let segment_of = |db: f32| (db - FLOOR_DB) / (CEILING_DB - FLOOR_DB) * segments;
    for ch in 0..2 {
        let lit = segment_of(levels.level_db[ch]);
        let held = segment_of(levels.hold_db[ch]).ceil() - 1.0;
        for i in 0..segments as usize {
            let i = i as f32;
            let db = FLOOR_DB + (i + 1.0) / segments * (CEILING_DB - FLOOR_DB);
            let on = if db > 0.0 {
                colors.clip
            } else if db > -9.0 {
                AMBER
            } else {
                colors.lit
            };
            let color = if i < lit || i == held {
                on
            } else {
                colors.grid
            };
            let min = area.min + Vec2::new(i * STEP, ch as f32 * 9.0);
            painter.rect_filled(Rect::from_min_size(min, Vec2::new(3.0, 7.0)), 0.5, color);
        }
    }
}

/// How the tail falls to -60 dB: bars over a time axis that is finer near the start.
pub fn tail_decay(ui: &mut egui::Ui, seconds: f32) {
    let colors = palette(ui.visuals().dark_mode);
    let (painter, area) = strip(ui);
    const AXIS_SECONDS: f32 = 12.0;
    let text = if seconds >= 60.0 {
        "> 60 s".to_owned()
    } else if seconds >= 9.95 {
        format!("{seconds:.0} s")
    } else {
        format!("{seconds:.1} s")
    };
    let label = painter.text(
        area.right_center(),
        Align2::RIGHT_CENTER,
        text,
        FontId::monospace(9.0),
        AMBER,
    );
    let width = label.left() - 6.0 - area.left();
    let bars = (width / 3.0).floor().max(1.0) as usize;
    for i in 0..=bars {
        let x = i as f32 / bars as f32;
        let level = 1.0 - AXIS_SECONDS * x * x / seconds;
        let x = area.left() + x * width;
        let color = if level > 0.0 { colors.lit } else { colors.grid };
        let top = area.bottom() - (level * area.height()).max(1.0);
        painter.line_segment(
            [egui::pos2(x, area.bottom()), egui::pos2(x, top)],
            Stroke::new(1.5, color),
        );
    }
}

/// Response of the tail filters from 20 Hz to 20 kHz.
pub fn tone_response(ui: &mut egui::Ui, hpf_hz: f32, lpf_hz: f32) {
    let colors = palette(ui.visuals().dark_mode);
    let (painter, area) = strip(ui);
    const RANGE_DB: f32 = 24.0;
    let points: Vec<_> = (0..=64)
        .map(|i| {
            let x = i as f32 / 64.0;
            let hz = 20.0 * 1000f32.powf(x);
            let high_pass = hz / hz.hypot(hpf_hz);
            let low_pass = lpf_hz / hz.hypot(lpf_hz);
            let level = 1.0 + gain_to_db(high_pass * low_pass) / RANGE_DB;
            area.left_bottom() + Vec2::new(x, -level.max(0.0)) * area.size()
        })
        .collect();
    fill_below(&painter, &points, area.bottom(), colors.bars);
    for hz in [100.0f32, 1_000.0, 10_000.0] {
        let x = area.left() + (hz / 20.0).log10() / 3.0 * area.width();
        painter.vline(x, area.y_range(), Stroke::new(1.0, colors.grid));
    }
    painter.add(Shape::line(points, Stroke::new(1.5, AMBER)));
}

/// The grain window with a marker for every grain that is sounding.
pub fn envelope_curve(
    ui: &mut egui::Ui,
    shape: EnvelopeShape,
    height: f32,
    grains: impl Iterator<Item = f32>,
) {
    let colors = palette(ui.visuals().dark_mode);
    let desired = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, colors.graph);
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0, colors.edge), StrokeKind::Inside);

    let area = rect.shrink(8.0);
    let grid = Stroke::new(1.0, colors.grid);
    for i in 1..4 {
        let t = i as f32 / 4.0;
        painter.vline(area.left() + area.width() * t, area.y_range(), grid);
        painter.hline(area.x_range(), area.top() + area.height() * t, grid);
    }

    let envelope = Envelope::new(shape);
    let at = |phase: f32| area.left_bottom() + Vec2::new(phase, -envelope.at(phase)) * area.size();

    const STEPS: usize = 120;
    let points: Vec<_> = (0..=STEPS).map(|i| at(i as f32 / STEPS as f32)).collect();
    for point in &points {
        painter.vline(
            point.x,
            point.y..=area.bottom(),
            Stroke::new(1.2, colors.bars),
        );
    }

    for phase in grains {
        let point = at(phase);
        painter.vline(
            point.x,
            point.y..=area.bottom(),
            Stroke::new(1.5, AMBER.gamma_multiply(0.55)),
        );
        painter.circle_filled(point, 6.0, AMBER.gamma_multiply(0.25));
        painter.circle_filled(point, 2.5, CREAM);
    }

    painter.add(Shape::line(
        points,
        Stroke::new(2.0, Color32::from_rgb(228, 193, 115)),
    ));
    let (attack_end, release_start) = envelope.corners();
    for phase in [0.0, attack_end, release_start, 1.0] {
        painter.circle_filled(at(phase), 3.5, Color32::from_rgb(241, 212, 143));
        painter.circle_stroke(at(phase), 4.0, Stroke::new(1.0, INK));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_rises_at_once_holds_and_falls_back() {
        let meters = Meters::default();
        let mut levels = Levels::default();
        assert!(!levels.running());
        meters.publish([1.0, 0.0], std::iter::empty());
        levels.update(&meters, 0.02);
        assert!(levels.running());
        assert!(levels.level_db[0].abs() < 1e-3);
        assert_eq!(levels.level_db[1], FLOOR_DB);
        for _ in 0..50 {
            levels.update(&meters, 0.02);
        }
        assert!(levels.level_db[0] < -25.0);
        assert!(levels.hold_db[0].abs() < 1e-3);
        for _ in 0..200 {
            levels.update(&meters, 0.02);
        }
        assert_eq!(levels.hold_db, [FLOOR_DB; 2]);
        assert!(!levels.running());
    }
}
