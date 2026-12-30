//! The menus on the shape tools' options bar.

use egui::{DragValue, Ui};
use photogon_core::doc::{Arrowheads, CombineOp};

use super::shape_options::{DrawMode, ShapeOptions, Sizing};
use super::shape_pick;
use crate::app::PhotogonApp;
use crate::commands::Command as C;
use crate::icons::{self, Icon, paths};
use crate::menus::items;

/// Path operations by name, picture and what they do.
pub(super) const OPS: [(CombineOp, &str, &[icons::Prim]); 4] = [
    (CombineOp::Add, "Combine Shapes", paths::ADD),
    (CombineOp::Subtract, "Subtract Front Shape", paths::SUBTRACT),
    (
        CombineOp::Intersect,
        "Intersect Shape Areas",
        paths::INTERSECT,
    ),
    (
        CombineOp::Exclude,
        "Exclude Overlapping Shapes",
        paths::EXCLUDE,
    ),
];

/// The path operations menu. A picked part of a shape changes with it.
pub(super) fn operations(app: &mut PhotogonApp, ui: &mut Ui, mode: DrawMode) {
    let o = &app.tools.options.shape;
    let now = match mode {
        DrawMode::Path => Some(o.path_op),
        _ => o.combine,
    };
    let picture = OPS
        .iter()
        .find(|p| Some(p.0) == now)
        .map_or(paths::NEW_LAYER, |p| p.2);
    let tip = "Path operations";
    let response = icons::prim_button(ui, picture, tip, false, 26.0);
    let mut pick = None;
    egui::Popup::menu(&response).show(|ui| {
        if mode != DrawMode::Path && ui.selectable_label(now.is_none(), "New Layer").clicked() {
            pick = Some(None);
        }
        for (op, name, _) in OPS {
            if ui.selectable_label(now == Some(op), name).clicked() {
                pick = Some(Some(op));
            }
        }
    });
    let Some(op) = pick else { return };
    if let Some(op) = op {
        shape_pick::set_op(app, op);
    }
    let o = &mut app.tools.options.shape;
    match (mode, op) {
        (DrawMode::Path, Some(op)) => o.path_op = op,
        _ => o.combine = op,
    }
}

/// Path alignment and arrangement.
pub(super) fn arranging(app: &mut PhotogonApp, ui: &mut Ui) {
    let response = icons::button(ui, Icon::AlignLeft, "Path alignment", false, 26.0);
    egui::Popup::menu(&response).show(|ui| {
        items(app, ui, &[C::AlignLeft, C::AlignHCenter, C::AlignRight]);
        items(app, ui, &[C::AlignTop, C::AlignVCenter, C::AlignBottom]);
        ui.separator();
        items(app, ui, &[C::DistributeHCenters, C::DistributeVCenters]);
        ui.weak("Lines up the chosen layers, or one layer with a selection.");
    });
    let response = icons::prim_button(ui, paths::ARRANGE, "Path arrangement", false, 26.0);
    egui::Popup::menu(&response).show(|ui| {
        items(app, ui, &[C::BringToFront, C::RaiseLayer]);
        items(app, ui, &[C::LowerLayer, C::SendToBack]);
    });
}

/// How a drag sets the size.
pub(super) fn sizing(ui: &mut Ui, o: &mut ShapeOptions) {
    let response = icons::button(ui, Icon::Gear, "More shape options", false, 26.0);
    let popup =
        egui::Popup::menu(&response).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    popup.show(|ui| {
        for (kind, name) in Sizing::ALL {
            ui.radio_value(&mut o.sizing, kind, name);
        }
        let pair = match o.sizing {
            Sizing::Fixed => Some((&mut o.fixed, " px", ["W ", "H "])),
            Sizing::Proportional => Some((&mut o.ratio, "", ["W ", "H "])),
            _ => None,
        };
        if let Some((pair, unit, names)) = pair {
            ui.horizontal(|ui| {
                for (v, name) in pair.iter_mut().zip(names) {
                    let drag = DragValue::new(v).range(0.1..=30_000.0);
                    ui.add(drag.prefix(name).suffix(unit));
                }
            });
        }
        ui.checkbox(&mut o.from_center, "From Center");
    });
}

pub(super) fn arrowheads(ui: &mut Ui, a: &mut Arrowheads) {
    ui.menu_button("Arrowheads", |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(&mut a.start, "Start");
            ui.checkbox(&mut a.end, "End");
        });
        for (v, name, range) in [
            (&mut a.width, "Width ", 0.1..=50.0),
            (&mut a.length, "Length ", 0.1..=50.0),
            (&mut a.concavity, "Concavity ", -0.5..=0.5),
        ] {
            let mut percent = *v * 100.0;
            let range = range.start() * 100.0..=range.end() * 100.0;
            let drag = DragValue::new(&mut percent).range(range).suffix(" %");
            if ui.add(drag.prefix(name)).changed() {
                *v = percent / 100.0;
            }
        }
        ui.weak("In percent of the line's weight.");
    });
}
