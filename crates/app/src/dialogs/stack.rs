//! File > Scripts > Load Files into Stack, and Edit > Auto-Align Layers and
//! Auto-Blend Layers.

use egui::{ComboBox, Context, Ui};
use photogon_core::stacking::{BlendMethod, Projection, StackMode};

use super::file_list::FileList;
use super::{Outcome, frame, frame_sized};
use crate::app::PhotogonApp;
use crate::panels::named;
use crate::stacking::StackPlan;

#[derive(Default)]
pub struct StackDialog {
    pub list: FileList,
    pub plan: StackPlan,
}

pub fn load(app: &mut PhotogonApp, ctx: &Context, d: &mut StackDialog) -> Outcome {
    match frame_sized(ctx, "Load Layers", "OK", 460.0, |ui| files(app, ui, d)) {
        Some(true) if !d.list.has(1) => Outcome::Keep,
        Some(true) => {
            app.load_stack(ctx, std::mem::take(&mut d.list.files), d.plan);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn files(app: &mut PhotogonApp, ui: &mut Ui, d: &mut StackDialog) {
    ui.label("Each file becomes a layer of one new document.");
    ui.add_space(4.0);
    d.list.show(app, ui, 170.0);
    ui.checkbox(
        &mut d.plan.align,
        "Attempt to Automatically Align Source Images",
    );
    ui.checkbox(
        &mut d.plan.smart,
        "Create Smart Object after Loading Layers",
    )
    .on_hover_text("One finished picture. The separate layers are not kept in it");
    ui.add_enabled_ui(d.plan.smart, |ui| {
        ui.horizontal(|ui| {
            ui.label("Stack Mode");
            let now = StackMode::ALL.iter().find(|m| m.0 == d.plan.mode);
            let combo = ComboBox::from_id_salt("stack-mode")
                .selected_text(now.map_or("", |m| m.1))
                .show_ui(ui, |ui| {
                    for (mode, name) in StackMode::ALL {
                        ui.selectable_value(&mut d.plan.mode, mode, name);
                    }
                });
            named::combo(combo.response, "Stack Mode");
        });
    });
}

#[derive(Clone, Copy, Default)]
pub struct AlignDialog {
    pub how: Projection,
}

pub fn align(app: &mut PhotogonApp, ctx: &Context, d: &mut AlignDialog) -> Outcome {
    let choice = frame(ctx, "Auto-Align Layers (basic)", "OK", |ui| {
        ui.strong("Projection");
        for (how, name, tip) in [
            (
                Projection::Auto,
                "Auto",
                "Moved, turned and seen from the right side",
            ),
            (
                Projection::Collage,
                "Collage",
                "Moved, turned and scaled, not bent",
            ),
            (Projection::Reposition, "Reposition", "Only moved"),
        ] {
            ui.radio_value(&mut d.how, how, name).on_hover_text(tip);
        }
        ui.add_space(4.0);
        ui.weak(
            "Pictures of one scene that overlap by about 40% or more are laid on each \
             other. A layer whose position is locked stays where it is.",
        );
    });
    if choice == Some(true) {
        app.align_layers(ctx, d.how);
    }
    choice.map_or(Outcome::Keep, |_| Outcome::Close)
}

pub struct BlendDialog {
    pub method: BlendMethod,
    pub even: bool,
}

impl Default for BlendDialog {
    fn default() -> Self {
        Self {
            method: BlendMethod::Panorama,
            even: true,
        }
    }
}

pub fn blend(app: &mut PhotogonApp, ctx: &Context, d: &mut BlendDialog) -> Outcome {
    let choice = frame(ctx, "Auto-Blend Layers (basic)", "OK", |ui| {
        ui.strong("Blend Method");
        for (method, name, tip) in [
            (
                BlendMethod::Panorama,
                "Panorama",
                "Side by side, with seams where they look alike",
            ),
            (
                BlendMethod::Stack,
                "Stack Images",
                "On top of each other: the sharpest parts of each",
            ),
        ] {
            ui.radio_value(&mut d.method, method, name)
                .on_hover_text(tip);
        }
        ui.add_space(4.0);
        ui.checkbox(&mut d.even, "Seamless Tones and Colors")
            .on_hover_text("Changes the colors of the layers so that no edge shows");
        ui.weak("Each layer gets a mask. A mask it has now becomes part of the new one.");
    });
    if choice == Some(true) {
        app.blend_layers(ctx, d.method, d.even);
    }
    choice.map_or(Outcome::Keep, |_| Outcome::Close)
}
