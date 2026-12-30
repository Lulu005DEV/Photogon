//! The Image menu.

use egui::Ui;

use super::entries::{item, items, named};
use super::{filters, mode_menu};
use crate::app::PhotogonApp;
use crate::commands::Command as C;

pub fn image_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.menu_button("Mode", |ui| mode_menu(app, ui));
    ui.menu_button("Adjustments", |ui| {
        super::tall(ui, |ui| filters::adjustments(app, ui));
    });
    ui.separator();
    items(app, ui, &[C::AutoTone, C::AutoContrast, C::AutoColor]);
    ui.separator();
    items(app, ui, &[C::ImageSize, C::Upscale, C::CanvasSize]);
    ui.menu_button("Image Rotation", |ui| rotation(app, ui));
    items(app, ui, &[C::CropToSelection, C::TrimImage, C::RevealAll]);
    ui.separator();
    items(
        app,
        ui,
        &[C::ImageDuplicate, C::ApplyImage, C::Calculations],
    );
    ui.separator();
    item(app, ui, C::DefineVariables);
    ui.separator();
    item(app, ui, C::Trap);
}

/// Short names, since the submenu's own name says what is turned.
fn rotation(app: &mut PhotogonApp, ui: &mut Ui) {
    for (command, name) in [
        (C::ImageHalfTurn, "180°"),
        (C::ImageClockwise, "90° Clockwise"),
        (C::ImageCounterClockwise, "90° Counter Clockwise"),
        (C::RotateCanvasAny, "Arbitrary…"),
    ] {
        named(app, ui, command, name);
    }
    ui.separator();
    items(app, ui, &[C::ImageFlipHorizontal, C::ImageFlipVertical]);
}
