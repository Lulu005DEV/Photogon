//! The right side of Export As: the kind of file and what goes into it.

use crate::widgets::Slider;
use egui::{ComboBox, DragValue, Ui};
use photogon_core::io::MetaKeep;
use photogon_core::transform::Method;

use super::ExportSettings;
use crate::settings::ExportKind;

pub fn show(ui: &mut Ui, s: &mut ExportSettings, original: (u32, u32), has_meta: bool) {
    file(ui, s);
    ui.separator();
    image(ui, s, original);
    ui.separator();
    ui.strong("Metadata");
    ui.add_enabled_ui(s.kind.keeps_metadata(), |ui| {
        for (keep, name) in [
            (MetaKeep::None, "None"),
            (MetaKeep::Contact, "Copyright and contact info"),
            (MetaKeep::All, "All of it"),
        ] {
            ui.radio_value(&mut s.metadata, keep, name);
        }
    })
    .response
    .on_disabled_hover_text("This kind of file does not keep photo metadata");
    if s.kind.keeps_metadata() && !has_meta {
        ui.weak("This picture has no photo metadata.");
    }
    ui.separator();
    ui.strong("Color Space");
    ui.add_enabled_ui(s.kind.converts(), |ui| {
        ui.checkbox(&mut s.srgb, "Convert to sRGB")
            .on_hover_text("What browsers and phones expect. Off: the document's own colors, which TIFF, PDF and JPEG files hold as CMYK too");
        ui.checkbox(&mut s.profile, "Embed Color Profile")
            .on_hover_text("Writes which colors the numbers stand for into the file");
    });
}

fn file(ui: &mut Ui, s: &mut ExportSettings) {
    ui.strong("File Settings");
    ui.horizontal(|ui| {
        let label = ui.label("File type");
        // Tall enough for every type: a list that hides half of itself
        // behind a scroll bar nobody can see looks as if it ends early.
        ComboBox::from_id_salt("export-kind")
            .height(420.0)
            .selected_text(s.kind.label())
            .show_ui(ui, |ui| {
                for kind in ExportKind::ALL {
                    if ui.selectable_label(s.kind == kind, kind.label()).clicked() {
                        s.choose(kind);
                    }
                }
            })
            .response
            .labelled_by(label.id);
    });
    if s.kind.is_webp() {
        ui.checkbox(&mut s.lossless, "Lossless");
    }
    if s.kind.has_quality(s.lossless) {
        ui.horizontal(|ui| {
            let label = ui.label("Quality");
            ui.spacing_mut().slider_width = 110.0;
            ui.add(Slider::new(&mut s.quality, 1..=100).suffix("%"))
                .labelled_by(label.id);
        });
    }
    if s.kind.keeps_transparency() {
        ui.checkbox(&mut s.transparency, "Transparency")
            .on_hover_text("Off: see-through parts become white");
    }
    if s.kind == ExportKind::Png {
        ui.checkbox(&mut s.smaller, "Smaller File (8-bit)")
            .on_hover_text("At most 256 colors, and pixels are either solid or empty");
    }
    if s.kind == ExportKind::Pdf {
        crate::dialogs::save_options::standard(ui, &mut s.pdf);
    }
    if let Some(note) = s.kind.note() {
        ui.weak(note);
    }
}

fn image(ui: &mut Ui, s: &mut ExportSettings, original: (u32, u32)) {
    ui.strong("Image Size");
    ui.horizontal(|ui| {
        let label = ui.label("Resample");
        ComboBox::from_id_salt("export-method")
            .selected_text(short(s.method))
            .width(150.0)
            .show_ui(ui, |ui| {
                for (method, name) in Method::ALL {
                    ui.selectable_value(&mut s.method, method, name);
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text("How new pixels are worked out when the size changes");
    });
    let own = s
        .rows
        .get(s.shown)
        .map_or(original, |r| r.resize().size(original.0, original.1));
    ui.strong("Canvas Size");
    let mut canvas = s.canvas.unwrap_or(own);
    let mut changed = false;
    ui.horizontal(|ui| {
        for (name, v) in [("Width:", &mut canvas.0), ("Height:", &mut canvas.1)] {
            let label = ui.label(name);
            let field = DragValue::new(v).range(1..=30_000).suffix(" px");
            changed |= ui.add(field).labelled_by(label.id).changed();
        }
    });
    if changed {
        s.canvas = Some(canvas);
    }
    ui.add_enabled_ui(s.canvas.is_some(), |ui| {
        if ui
            .button("Reset")
            .on_hover_text("The canvas is as large as the picture")
            .clicked()
        {
            s.canvas = None;
        }
    });
}

/// The method's name without the note in brackets.
fn short(method: Method) -> &'static str {
    let name = method.label();
    name.rfind(" (").map_or(name, |i| &name[..i])
}
