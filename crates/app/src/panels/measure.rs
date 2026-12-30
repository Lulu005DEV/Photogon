//! Measurements: live readouts of the colour samplers and the ruler, the
//! count, and the notes and slices of the picture.

use egui::{Color32, Sense, Ui, vec2};
use photogon_core::IRect;
use photogon_core::composite::render_display;

use crate::app::PhotogonApp;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tab() else {
        ui.weak("No picture open.");
        return;
    };
    let marks = tab.doc.extras.marks.clone();
    ui.strong("Color samplers");
    if marks.samplers.is_empty() {
        ui.weak("Pin up to four points with the Color Sampler tool.");
    }
    for (i, &(x, y)) in marks.samplers.iter().enumerate() {
        let c = render_display(&tab.doc, IRect::new(x, y, 1, 1))[0];
        ui.horizontal(|ui| {
            let (swatch, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            ui.painter()
                .rect_filled(swatch, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
            ui.label(format!(
                "{}: {x}, {y}   R {} G {} B {}   A {}   #{:02X}{:02X}{:02X}",
                i + 1,
                c[0],
                c[1],
                c[2],
                c[3],
                c[0],
                c[1],
                c[2]
            ));
        });
    }
    ui.separator();
    ui.strong("Ruler");
    match marks.ruler {
        Some(r) => {
            ui.label(format!("{:.1} px at {:.1}\u{b0}", r.length(), r.angle()));
            ui.label(format!(
                "\u{394}X {:.1}   \u{394}Y {:.1}",
                r.to.0 - r.from.0,
                r.to.1 - r.from.1
            ));
        }
        None => {
            ui.weak("Drag a line with the Ruler tool.");
        }
    }
    ui.separator();
    ui.strong("Count");
    ui.label(format!("Total: {}", marks.counts.len()));
    ui.separator();
    ui.strong("Notes");
    let mut gone = None;
    for note in &marks.notes {
        ui.horizontal(|ui| {
            let first = note.text.lines().next().unwrap_or("");
            ui.label(format!("{}: {first}", note.id));
            if ui
                .small_button(format!("Delete note {}", note.id))
                .clicked()
            {
                gone = Some(note.id);
            }
        });
    }
    if marks.notes.is_empty() {
        ui.weak("Click with the Note tool to leave a note.");
    }
    ui.separator();
    ui.label(format!("Slices: {}", marks.slices.len()));
    ui.weak("Saved in .photogon projects. PSD files keep slices, notes and counts.");
    if let Some(id) = gone
        && let Some(tab) = app.tab_mut()
    {
        tab.edit("Remove Note", |doc| {
            doc.extras.marks.notes.retain(|n| n.id != id)
        });
    }
}
