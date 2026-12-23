use nih_plug_egui::egui::{self, Color32, Stroke, Vec2};

pub(super) struct Palette {
    pub background: Color32,
    pub panel: Color32,
    pub edge: Color32,
    pub text: Color32,
    pub title: Color32,
    pub sand: Color32,
    pub copper: Color32,
    pub gold: Color32,
    pub active: Color32,
    pub button: Color32,
    pub hover: Color32,
    pub highlight: Color32,
    pub shadow: Color32,
    pub well: Color32,
    pub knob_shadow: Color32,
    pub knob: Color32,
    pub cap: Color32,
    pub ticks: Color32,
    pub graph: Color32,
    pub grid: Color32,
    pub bars: Color32,
    /// Lit parts of the displays.
    pub lit: Color32,
    pub clip: Color32,
    /// Unused part of a knob's value ring.
    pub track: Color32,
}

const LIGHT: Palette = Palette {
    background: Color32::from_rgb(190, 177, 145),
    panel: Color32::from_rgb(222, 211, 180),
    edge: Color32::from_rgb(122, 108, 80),
    text: Color32::from_rgb(58, 51, 41),
    title: super::INK,
    sand: Color32::from_rgb(111, 75, 47),
    copper: Color32::from_rgb(132, 77, 58),
    gold: Color32::from_rgb(130, 91, 44),
    active: Color32::from_rgb(119, 67, 48),
    button: Color32::from_rgb(235, 224, 195),
    hover: super::CREAM,
    highlight: Color32::from_rgb(255, 248, 225),
    shadow: Color32::from_rgb(100, 88, 67),
    well: super::INK,
    knob_shadow: Color32::from_rgb(143, 130, 101),
    knob: Color32::from_rgb(63, 59, 51),
    cap: Color32::from_rgb(83, 77, 64),
    ticks: Color32::from_rgb(122, 108, 80),
    graph: Color32::from_rgb(51, 53, 43),
    grid: Color32::from_rgb(80, 79, 61),
    bars: Color32::from_rgb(91, 86, 59),
    lit: Color32::from_rgb(190, 164, 104),
    clip: Color32::from_rgb(226, 92, 62),
    track: Color32::from_rgb(190, 177, 145),
};

const DARK: Palette = Palette {
    background: Color32::from_rgb(23, 25, 28),
    panel: Color32::from_rgb(37, 40, 45),
    edge: Color32::from_rgb(79, 84, 91),
    text: Color32::from_rgb(222, 219, 211),
    title: super::CREAM,
    sand: Color32::from_rgb(226, 191, 155),
    copper: Color32::from_rgb(245, 159, 125),
    gold: super::AMBER,
    active: Color32::from_rgb(140, 70, 46),
    button: Color32::from_rgb(50, 54, 60),
    hover: Color32::from_rgb(72, 76, 82),
    highlight: Color32::from_rgb(87, 91, 96),
    shadow: Color32::from_rgb(11, 12, 15),
    well: Color32::from_rgb(15, 17, 20),
    knob_shadow: Color32::from_rgb(11, 12, 15),
    knob: Color32::from_rgb(26, 28, 32),
    cap: Color32::from_rgb(57, 61, 68),
    ticks: Color32::from_rgb(143, 146, 150),
    graph: Color32::from_rgb(19, 21, 24),
    grid: Color32::from_rgb(53, 56, 60),
    bars: Color32::from_rgb(85, 72, 54),
    lit: Color32::from_rgb(184, 148, 100),
    clip: Color32::from_rgb(240, 98, 70),
    track: Color32::from_rgb(57, 61, 68),
};

pub(super) fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

pub(super) fn apply(ctx: &egui::Context, dark: bool) {
    if ctx.style().visuals.dark_mode != dark {
        ctx.set_visuals(if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        });
    }
}

pub(super) fn toggle(ui: &mut egui::Ui) -> bool {
    let dark = ui.visuals().dark_mode;
    let colors = palette(dark);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::click());
    let painter = ui.painter();
    let center = rect.center();
    let fill = if response.hovered() || response.has_focus() {
        colors.hover
    } else {
        colors.panel
    };
    painter.rect_filled(rect, 5.0, fill);
    painter.rect_stroke(
        rect,
        5.0,
        Stroke::new(1.0, colors.edge),
        egui::StrokeKind::Inside,
    );
    if dark {
        painter.circle_filled(center, 4.0, super::AMBER);
        for index in 0..8 {
            let dir = Vec2::angled(index as f32 * std::f32::consts::FRAC_PI_4);
            painter.line_segment(
                [center + dir * 5.5, center + dir * 8.0],
                Stroke::new(1.5, super::AMBER),
            );
        }
    } else {
        painter.circle_filled(center, 7.0, colors.title);
        painter.circle_filled(center + Vec2::new(3.0, -3.0), 6.0, fill);
    }
    response
        .on_hover_text(if dark { "Light theme" } else { "Dark theme" })
        .clicked()
}
