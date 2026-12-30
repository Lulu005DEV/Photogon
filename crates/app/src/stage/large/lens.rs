//! The settings of Lens Blur, and choosing what is sharp.

use egui::{CursorIcon, Ui};
use photogon_core::filter::window::Large;

use super::Work;
use super::blur_side::percent;
use super::maps::choose;
use crate::stage::easel::Shown;
use crate::tools::input::Phase;
use crate::widgets::{ComboBox, Slider};

const SHAPES: [(u32, &str); 6] = [
    (3, "Triangle (3)"),
    (4, "Square (4)"),
    (5, "Pentagon (5)"),
    (6, "Hexagon (6)"),
    (7, "Heptagon (7)"),
    (8, "Octagon (8)"),
];

fn whole(v: &mut f32, high: f32) -> Slider<'_> {
    Slider::new(v, 0.0..=high).max_decimals(0)
}

pub(super) fn side(ui: &mut Ui, w: &mut Work) {
    let Large::LensBlur(l) = &mut w.large else {
        return;
    };
    ui.strong("Depth Map");
    if choose(ui, "Source", &mut w.source, &w.doc, w.layer) {
        l.depth = w.source.sheet(&w.doc, w.layer);
    }
    ui.add_enabled_ui(l.depth.is_some(), |ui| {
        ui.add(whole(&mut l.focus, 255.0).text("Blur Focal Distance"));
        ui.checkbox(&mut l.invert, "Invert");
    });
    ui.separator();
    ui.strong("Iris");
    let now = SHAPES.iter().find(|s| s.0 == l.blades);
    ComboBox::from_label("Shape")
        .selected_text(now.map_or("", |s| s.1))
        .show_ui(ui, |ui| {
            for (n, name) in SHAPES {
                ui.selectable_value(&mut l.blades, n, name);
            }
        });
    ui.add(whole(&mut l.radius, 100.0).text("Radius"));
    percent(ui, "Blade Curvature", &mut l.curve);
    ui.add(whole(&mut l.angle, 360.0).text("Rotation"));
    ui.separator();
    ui.strong("Specular Highlights");
    percent(ui, "Brightness", &mut l.light);
    ui.add(whole(&mut l.threshold, 255.0).text("Threshold"));
    ui.separator();
    ui.strong("Noise");
    percent(ui, "Amount", &mut l.noise);
    ui.horizontal(|ui| {
        ui.radio_value(&mut l.gaussian, false, "Uniform");
        ui.radio_value(&mut l.gaussian, true, "Gaussian");
    });
    ui.checkbox(&mut l.one_color, "Monochromatic");
}

/// A click makes what is there sharp.
pub(super) fn pointers(w: &mut Work, shown: &Shown) {
    let canvas = w.doc.canvas();
    let Large::LensBlur(l) = &w.large else {
        return;
    };
    if l.depth.is_none() {
        return;
    }
    if shown.over.is_some() {
        shown.response.ctx.set_cursor_icon(CursorIcon::Crosshair);
    }
    for p in shown.pointers.iter().filter(|p| p.phase == Phase::Press) {
        w.note_step();
        if let Large::LensBlur(l) = &mut w.large
            && let Some(v) = l.depth_at((p.x, p.y), canvas)
        {
            l.focus = v.round();
            w.look.touch();
        }
    }
}
