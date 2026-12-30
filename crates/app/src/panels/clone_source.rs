//! Clone Source: up to five places to copy from, each scaled, turned or
//! mirrored its own way, for the Clone Stamp and the Healing Brush.

use egui::{DragValue, Ui};

use crate::app::PhotogonApp;
use crate::tools::sources::{SLOTS, Slot};

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let sources = &mut app.tools.sources;
    let mut changed = false;
    ui.horizontal(|ui| {
        for i in 0..SLOTS {
            let set = sources.slots[i].is_some();
            let name = if set {
                format!("{}\u{2022}", i + 1)
            } else {
                (i + 1).to_string()
            };
            let tip = if set {
                "Source in use: click to copy from it"
            } else {
                "Empty: Alt-click in the picture with the Clone Stamp or Healing Brush"
            };
            if ui
                .selectable_label(sources.active == i, name)
                .on_hover_text(crate::settings::keys(tip))
                .clicked()
            {
                sources.active = i;
                changed = true;
            }
        }
    });
    let active = sources.active;
    match &mut sources.slots[active] {
        Some(slot) => changed |= edit(ui, slot),
        None => {
            ui.weak(crate::settings::keys(
                "Alt-click with the Clone Stamp or Healing Brush to set this source.",
            ));
        }
    }
    if ui.button("Clear this source").clicked() && sources.slots[active].take().is_some() {
        changed = true;
    }
    ui.separator();
    ui.checkbox(&mut sources.overlay, "Show overlay")
        .on_hover_text("Shows the source, within the brush, under the pointer");
    ui.horizontal(|ui| {
        let text = ui.label("Overlay opacity");
        let mut shown = sources.overlay_opacity * 100.0;
        let drag = DragValue::new(&mut shown)
            .range(1.0..=100.0)
            .suffix("%")
            .max_decimals(0);
        if ui
            .add_enabled(sources.overlay, drag)
            .labelled_by(text.id)
            .changed()
        {
            sources.overlay_opacity = shown / 100.0;
        }
    });
    // A new source or a changed one starts a new alignment.
    if changed {
        app.tools.clone_offset = None;
    }
}

/// Edits one source; true if anything changed.
fn edit(ui: &mut Ui, slot: &mut Slot) -> bool {
    let before = *slot;
    ui.horizontal(|ui| {
        let x = ui.label("X");
        ui.add(DragValue::new(&mut slot.at.0).max_decimals(0))
            .labelled_by(x.id);
        let y = ui.label("Y");
        ui.add(DragValue::new(&mut slot.at.1).max_decimals(0))
            .labelled_by(y.id);
    });
    ui.horizontal(|ui| {
        let scale = ui.label("Scale");
        let drag = DragValue::new(&mut slot.scale)
            .range(5.0..=2000.0)
            .suffix("%")
            .max_decimals(1);
        ui.add(drag).labelled_by(scale.id);
        let angle = ui.label("Rotate");
        let drag = DragValue::new(&mut slot.angle)
            .range(-180.0..=180.0)
            .suffix("\u{b0}")
            .max_decimals(1);
        ui.add(drag).labelled_by(angle.id);
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut slot.flip, "Flip horizontally");
        if ui
            .add_enabled(!slot.is_plain(), egui::Button::new("Reset transform"))
            .on_hover_text("Back to the same size, turn and side")
            .clicked()
        {
            *slot = Slot::new(slot.at);
        }
    });
    *slot != before
}
