//! The Stroke Type menu: solid, dashed or dotted, and how a stroke ends,
//! turns and sits on the outline.

use egui::{DragValue, Ui};
use photogon_core::doc::{LineCap, LineJoin, StrokeAlign, StrokeStyle};

pub(super) fn choices<T: PartialEq + Copy>(
    ui: &mut Ui,
    label: &str,
    value: &mut T,
    all: &[(T, &str)],
) {
    ui.horizontal(|ui| {
        ui.label(label);
        for &(v, name) in all {
            ui.selectable_value(value, v, name);
        }
    });
}

/// Solid, dashed or dotted, and how the line ends, turns and sits.
pub(super) fn stroke_type(ui: &mut Ui, s: &mut StrokeStyle) {
    ui.horizontal(|ui| {
        let plain = !s.is_dashed();
        if ui.selectable_label(plain, "Solid").clicked() {
            s.dash = [0.0; 2];
        }
        if ui
            .selectable_label(!plain && s.cap != LineCap::Round, "Dashed")
            .clicked()
        {
            (s.dash, s.cap) = ([4.0, 2.0], LineCap::Butt);
        }
        if ui
            .selectable_label(!plain && s.cap == LineCap::Round, "Dotted")
            .clicked()
        {
            (s.dash, s.cap) = ([0.01, 2.0], LineCap::Round);
        }
    });
    let sides = [
        (StrokeAlign::Inside, "Inside"),
        (StrokeAlign::Centre, "Center"),
        (StrokeAlign::Outside, "Outside"),
    ];
    choices(ui, "Align", &mut s.align, &sides);
    let caps = [
        (LineCap::Butt, "Butt"),
        (LineCap::Round, "Round"),
        (LineCap::Square, "Square"),
    ];
    choices(ui, "Caps", &mut s.cap, &caps);
    let joins = [
        (LineJoin::Miter, "Miter"),
        (LineJoin::Round, "Round"),
        (LineJoin::Bevel, "Bevel"),
    ];
    choices(ui, "Corners", &mut s.join, &joins);
    if s.is_dashed() {
        ui.horizontal(|ui| {
            for (i, name) in ["Dash ", "Gap "].into_iter().enumerate() {
                let drag = DragValue::new(&mut s.dash[i]).range(0.01..=50.0).speed(0.1);
                ui.add(drag.prefix(name));
            }
        });
        ui.weak("In stroke widths.");
    }
}
