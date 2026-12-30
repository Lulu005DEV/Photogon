//! The text-layer part of Properties: text on a path.

use egui::{Button, DragValue, Ui};
use photogon_core::doc::TextPath;

use crate::app::PhotogonApp;
use crate::tools::{spec_of, update_text};

fn path_controls(app: &mut PhotogonApp, ui: &mut Ui, id: photogon_core::LayerId) {
    let Some(spec) = spec_of(app, id) else {
        return;
    };
    let current = app
        .tab()
        .and_then(|t| app.tools.pen.current(t))
        .filter(|p| !p.is_empty())
        .map(|p| (p.name.clone(), p.commands()));
    match spec.on_path.as_ref() {
        None => {
            let text = current.as_ref().map_or_else(
                || "Attach to path (draw one with the Pen first)".to_owned(),
                |(name, _)| format!("Attach to path \u{201c}{name}\u{201d}"),
            );
            if ui
                .add_enabled(current.is_some(), Button::new(text))
                .clicked()
                && let Some((_, commands)) = current
            {
                crate::commands::attach_text(app, id, commands);
            }
        }
        Some(path) => {
            let mut next: TextPath = path.clone();
            ui.horizontal(|ui| {
                let label = ui.label("Start");
                ui.add(DragValue::new(&mut next.start).speed(1.0).suffix(" px"))
                    .labelled_by(label.id);
                ui.checkbox(&mut next.flip, "Other side");
            });
            if next != *path {
                update_text(app, id, |s| s.on_path = Some(next));
            }
            if ui.button("Detach from path").clicked() {
                update_text(app, id, |s| s.on_path = None);
            }
        }
    }
}

/// Shown in Properties for a text layer.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let id = app.tab().and_then(|t| t.doc.active);
    let Some(id) = id.filter(|&id| spec_of(app, id).is_some()) else {
        return;
    };
    super::dynamic_text::show(app, ui, id);
    if spec_of(app, id).is_some_and(|s| s.dynamic().is_none()) {
        path_controls(app, ui, id);
    }
    ui.separator();
}
