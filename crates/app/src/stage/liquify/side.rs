//! The tools at the left of the Liquify window and the settings at its right.

use super::side_masks::{behind, masks, view};
use egui::{Button, Key, ScrollArea, Ui};
use photogon_core::filter::liquify::{self, Tool};

use super::Work;
use crate::app::PhotogonApp;
use crate::icons::liquify as pictures;
use crate::icons::{self, Icon, Prim};
use crate::widgets::Slider;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kit {
    Tool(Tool),
    Hand,
    Zoom,
}

pub const TOOLS: [(Kit, Key, &[Prim], &str); 9] = [
    (
        Kit::Tool(Tool::ForwardWarp),
        Key::W,
        pictures::FORWARD,
        "Forward Warp Tool (W)",
    ),
    (
        Kit::Tool(Tool::Reconstruct),
        Key::R,
        pictures::RECONSTRUCT,
        "Reconstruct Tool (R)",
    ),
    (
        Kit::Tool(Tool::Smooth),
        Key::E,
        pictures::SMOOTH,
        "Smooth Tool (E)",
    ),
    (
        Kit::Tool(Tool::TwirlClockwise),
        Key::C,
        pictures::TWIRL,
        "Twirl Clockwise Tool (C)",
    ),
    (
        Kit::Tool(Tool::Pucker),
        Key::S,
        pictures::PUCKER,
        "Pucker Tool (S)",
    ),
    (
        Kit::Tool(Tool::Bloat),
        Key::B,
        pictures::BLOAT,
        "Bloat Tool (B)",
    ),
    (
        Kit::Tool(Tool::PushLeft),
        Key::O,
        pictures::PUSH_LEFT,
        "Push Left Tool (O)",
    ),
    (
        Kit::Tool(Tool::Freeze),
        Key::F,
        pictures::FREEZE,
        "Freeze Mask Tool (F)",
    ),
    (
        Kit::Tool(Tool::Thaw),
        Key::D,
        pictures::THAW,
        "Thaw Mask Tool (D)",
    ),
];

pub(super) fn tools(ui: &mut Ui, w: &mut Work) {
    ui.add_space(6.0);
    ui.vertical_centered(|ui| {
        for (kit, _, picture, tip) in TOOLS {
            if icons::prim_button(ui, picture, tip, w.kit == kit, 32.0).clicked() {
                w.kit = kit;
            }
        }
        ui.separator();
        for (kit, icon, tip) in [
            (Kit::Hand, Icon::Hand, "Hand Tool (H)"),
            (Kit::Zoom, Icon::Zoom, "Zoom Tool (Z)"),
        ] {
            if icons::button(ui, icon, tip, w.kit == kit, 32.0).clicked() {
                w.kit = kit;
            }
        }
    });
}

pub(super) fn percent(ui: &mut Ui, name: &str, value: &mut f32, low: f32) {
    let slider = Slider::new(value, low..=100.0).max_decimals(0).suffix("%");
    ui.add(slider.text(name));
}

pub(super) fn controls(ui: &mut Ui, w: &mut Work) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(4.0);
            ui.strong("Brush Tool Options");
            let size = Slider::new(&mut w.size, 1.0..=15000.0).logarithmic(true);
            ui.add(size.max_decimals(0).suffix(" px").text("Size"));
            percent(ui, "Density", &mut w.density, 0.0);
            percent(ui, "Pressure", &mut w.pressure, 1.0);
            percent(ui, "Rate", &mut w.rate, 0.0);
            ui.checkbox(&mut w.pen, "Stylus Pressure");
            ui.checkbox(&mut w.pin, "Pin Edges")
                .on_hover_text("Keeps the edges of the picture from coming inside");
            ui.separator();
            rebuild(ui, w);
            ui.separator();
            files_row(ui, w);
            ui.separator();
            masks(ui, w);
            ui.separator();
            view(ui, w);
            ui.separator();
            behind(ui, w);
        });
}

fn rebuild(ui: &mut Ui, w: &mut Work) {
    ui.strong("Brush Reconstruct Options");
    let changed = !w.mesh.is_identity();
    ui.horizontal(|ui| {
        if ui
            .add_enabled(changed, Button::new("Reconstruct…"))
            .clicked()
        {
            w.back = Some((50.0, w.mesh.clone()));
            w.note();
        }
        if ui
            .add_enabled(changed, Button::new("Restore All"))
            .clicked()
        {
            w.note();
            w.mesh.reset();
        }
    });
    // How much of it all is left, seen while the slider moves.
    let mut done = false;
    if let Some((amount, full)) = &mut w.back {
        percent(ui, "Amount", amount, 0.0);
        w.mesh.clone_from(full);
        w.mesh.reconstruct(1.0 - *amount / 100.0);
        ui.horizontal(|ui| {
            done = ui.button("Keep").clicked();
            if ui.button("Take Back").clicked() {
                w.mesh.clone_from(full);
                w.steps.forget();
                done = true;
            }
        });
    }
    if done {
        w.back = None;
    }
}

fn files_row(ui: &mut Ui, w: &mut Work) {
    ui.strong("Mesh");
    ui.horizontal(|ui| {
        w.load |= ui.button("Load Mesh…").clicked();
        let changed = !w.mesh.is_identity();
        w.save |= ui.add_enabled(changed, Button::new("Save Mesh…")).clicked();
    });
}

/// Answers the buttons for a file.
pub(super) fn files(app: &mut PhotogonApp, w: &mut Work) {
    const KINDS: &[crate::files::Filter] = &[("Photogon mesh", &["mesh"])];
    if std::mem::take(&mut w.load)
        && let Some(path) = app.picker.open_kind(None, KINDS)
    {
        match liquify::load(&path) {
            Ok(mesh) => {
                w.note();
                w.mesh = mesh.fitted(w.doc.width as i32, w.doc.height as i32);
            }
            Err(e) => app.warn("Could not read the mesh", vec![e.to_string()]),
        }
    }
    if std::mem::take(&mut w.save)
        && let Some(path) = app.picker.save(None, "Untitled.mesh", KINDS)
        && let Err(e) = liquify::save(&path, &w.mesh)
    {
        app.warn("Could not save the mesh", vec![e.to_string()]);
    }
}
