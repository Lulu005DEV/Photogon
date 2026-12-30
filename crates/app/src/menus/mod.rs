//! The menu bar.

use egui::{MenuBar, Ui};

use crate::app::PhotogonApp;
use crate::commands::Command;

mod context;
mod edit;
mod entries;
mod file;
mod filters;
mod fx;
mod help;
mod image;
mod layer;
mod layer_context;
mod layer_parts;
mod select;
mod smart;
mod tick;
mod type_menu;
mod view;
pub mod window;

pub use context::{beside_menu, canvas_menu, tab_menu};
pub(crate) use entries::items;
pub use entries::{item, named, toggle, toggle_named, with_shortcut};
pub use file::file_menu;
use filters::filters;
pub use layer::{adjustment_layers, fill_layers, layer_menu};
pub use layer_context::layer_context;
pub use layer_parts::style_menu;
pub use select::modify as modify_selection;
pub use smart::smart_filter;
pub use tick::{gutter, ticked};

fn mode_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    gutter(ui);
    let current = app.tab().map(|t| t.doc.info.mode.clone());
    for command in [
        C::ModeBitmap,
        C::ModeGray,
        C::ModeDuotone,
        C::ModeIndexed,
        C::ModeRgb,
        C::ModeCmyk,
        C::ModeLab,
        C::ModeMultichannel,
    ] {
        let on = current.as_ref().is_some_and(|m| is_current(command, m));
        toggle(app, ui, command, on, mode_note(command));
    }
    ui.separator();
    items(app, ui, &[C::ModeEight, C::ModeSixteen, C::ModeFloat]);
    // For projects from before 32-bit pictures were amounts of light.
    if C::LinearLight.enabled(app) {
        items(app, ui, &[C::LinearLight]);
    }
}

fn is_current(command: Command, mode: &photogon_core::mode::ColorMode) -> bool {
    use Command as C;
    use photogon_core::mode::ColorMode as M;
    matches!(
        (command, mode),
        (C::ModeBitmap, M::Bitmap)
            | (C::ModeGray, M::Gray)
            | (C::ModeDuotone, M::Duotone(_))
            | (C::ModeIndexed, M::Indexed(_))
            | (C::ModeRgb, M::Rgb)
            | (C::ModeCmyk, M::Cmyk)
            | (C::ModeLab, M::Lab)
            | (C::ModeMultichannel, M::Multichannel)
    )
}

fn mode_note(command: Command) -> &'static str {
    match command {
        Command::ModeCmyk => {
            "Basic: pixels are kept inside the gamut of the shipped FOGRA39L press profile and TIFF export separates to CMYK. Not checked against a press proof or Photoshop."
        }
        Command::ModeLab => {
            "Basic: the picture stays sRGB; the L, a and b channels are computed views."
        }
        Command::ModeMultichannel => "Basic: flattens the picture; the plates are computed views.",
        Command::ModeIndexed | Command::ModeBitmap => "Flattens the layers.",
        _ => "",
    }
}

/// A long menu: in a low window it scrolls instead of running off the screen.
pub fn tall<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let room = (ui.ctx().content_rect().height() - 48.0).max(120.0);
    egui::ScrollArea::vertical()
        .max_height(room)
        .min_scrolled_height(room)
        .show(ui, |ui| {
            // Room for the scroll bar beside the shortcuts.
            let margin = egui::Margin {
                right: 6,
                ..egui::Margin::ZERO
            };
            egui::Frame::NONE
                .inner_margin(margin)
                .show(ui, contents)
                .inner
        })
        .inner
}

type Menu = fn(&mut PhotogonApp, &mut Ui);

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let all: [(&str, Menu); 10] = [
        ("File", file_menu),
        ("Edit", edit::edit_menu),
        ("Image", image::image_menu),
        ("Layer", layer_menu),
        ("Type", type_menu::show),
        ("Select", select::select_menu),
        ("Filter", filters),
        ("View", view::view_menu),
        ("Window", window::window_menu),
        ("Help", help::help_menu),
    ];
    MenuBar::new().ui(ui, |ui| {
        for (name, menu) in all {
            // On a small screen, or one that is scaled up, most are too long.
            ui.menu_button(name, |ui| tall(ui, |ui| menu(app, ui)));
        }
    });
}
