//! The smart object of the active layer: what is in it and what can be done
//! with it. Its filters are listed in the Layers panel.

use egui::Ui;
use photogon_core::LayerKind;
use photogon_core::doc::{FramePart, LinkState};

use crate::app::PhotogonApp;
use crate::commands::Command as C;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tabs.get(app.current) else {
        return;
    };
    let Some(layer) = tab.doc.active_layer() else {
        return;
    };
    let LayerKind::Smart(spec) = &layer.props.kind else {
        return;
    };
    let source = spec.source;
    let framed = layer.frame().is_some();
    if framed {
        frame(app, ui);
    }
    let Some(tab) = app.tabs.get(app.current) else {
        return;
    };
    let Some(source) = tab.doc.source(source) else {
        return;
    };
    let copies = tab.doc.smart_users(source.id).len();
    ui.separator();
    let state = app.layer_panel.links.state(&tab.doc, source.id);
    ui.weak(match &source.link {
        Some(_) => "Linked smart object",
        None => "Embedded smart object",
    });
    ui.label(format!("Original: {} × {} px", source.w, source.h));
    if copies > 1 {
        ui.label(format!("{copies} layers show it"))
            .on_hover_text("Saving its contents changes all of them.");
    }
    if let Some(link) = &source.link {
        let path = link.path.display().to_string();
        let name = crate::files::file_name(&link.path);
        ui.label(format!("Linked to {name}")).on_hover_text(path);
    }
    let mut run = None;
    let mut button = |app: &PhotogonApp, ui: &mut Ui, label: &str, command: C| {
        let on = command.enabled(app);
        if ui.add_enabled(on, egui::Button::new(label)).clicked() {
            run = Some(command);
        }
    };
    match state {
        Some(LinkState::Changed) => {
            ui.colored_label(crate::theme::accent(), "The file has changed.");
            button(app, ui, "Update", C::UpdateLinked);
        }
        Some(LinkState::Missing) => {
            ui.colored_label(crate::theme::accent(), "The file is missing.");
            button(app, ui, "Relink to File…", C::ReplaceContents);
        }
        _ => {}
    }
    if let Some(command) = run {
        let ctx = ui.ctx().clone();
        app.run(&ctx, command);
    }
}

/// Which part of a frame is picked, and what can go into it.
fn frame(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let Some(id) = tab.doc.active else {
        return;
    };
    let empty = tab.doc.is_empty_frame(id);
    ui.separator();
    ui.weak("Frame");
    if empty {
        ui.label("Empty: place or drop a picture into it.");
    } else {
        let mut part = tab.frame_part(id);
        ui.horizontal(|ui| {
            ui.label("Change");
            for (of, name) in [
                (FramePart::Frame, "Frame"),
                (FramePart::Content, "Contents"),
                (FramePart::Both, "Both"),
            ] {
                ui.selectable_value(&mut part, of, name);
            }
        });
        if part != tab.frame_part(id) {
            tab.pick_part(id, part);
        }
    }
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        for (label, command) in [("Place…", C::PlaceFile), ("Place linked…", C::PlaceLinked)] {
            if ui.button(label).clicked() {
                app.run(&ctx, command);
            }
        }
    });
}
