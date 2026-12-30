//! The options bars of Colour Sampler, Ruler and Count.

use egui::Ui;

use crate::app::PhotogonApp;

pub fn sampler(app: &mut PhotogonApp, ui: &mut Ui) {
    let used = app.tab().map_or(0, |t| t.doc.extras.marks.samplers.len());
    ui.label(format!("{used} of 4 samplers"));
    crate::widgets::hint(
        ui,
        "Click to pin a point, drag to move it, Alt-click to remove it. Readouts are in Measurements.",
    );
    if ui
        .add_enabled(used > 0, egui::Button::new("Clear samplers"))
        .clicked()
        && let Some(tab) = app.tab_mut()
    {
        tab.edit("Clear Samplers", |doc| doc.extras.marks.samplers.clear());
    }
}

pub fn ruler(app: &mut PhotogonApp, ui: &mut Ui) {
    let ruler = app.tab().and_then(|t| t.doc.extras.marks.ruler);
    match ruler {
        Some(r) => {
            ui.label(format!(
                "{:.1} px at {:.1}\u{b0}   \u{394}X {:.1}   \u{394}Y {:.1}",
                r.length(),
                r.angle(),
                r.to.0 - r.from.0,
                r.to.1 - r.from.1
            ));
        }
        None => {
            crate::widgets::hint(
                ui,
                "Drag a line across the picture. Shift keeps it to 45\u{b0} steps.",
            );
        }
    }
    if ui
        .add_enabled(ruler.is_some(), egui::Button::new("Clear ruler"))
        .clicked()
        && let Some(tab) = app.tab_mut()
    {
        tab.edit("Clear Ruler", |doc| doc.extras.marks.ruler = None);
    }
}

pub fn count(app: &mut PhotogonApp, ui: &mut Ui) {
    let total = app.tab().map_or(0, |t| t.doc.extras.marks.counts.len());
    ui.label(format!("Count: {total}"));
    crate::widgets::hint(
        ui,
        "Click to number what you count. Alt-click removes the nearest.",
    );
    if ui
        .add_enabled(total > 0, egui::Button::new("Clear counts"))
        .clicked()
        && let Some(tab) = app.tab_mut()
    {
        tab.edit("Clear Counts", |doc| doc.extras.marks.counts.clear());
    }
}
