//! Help > About Photogon.

use egui::{Context, Id, Modal, Ui};

use super::{Outcome, last_line};
use crate::app::PhotogonApp;

mod licenses;

/// Where the source and the downloads are.
const HOME: &str = "github.com/Lulu005DEV/Photogon";

/// What of this version was ever tried.
const TRIED: &str = if cfg!(target_os = "macos") {
    "The Mac version is put together on Linux and has been used on few Macs."
} else if cfg!(windows) {
    "The Windows version has mostly run under Wine, not on real Windows."
} else {
    "The Linux version is made and tested on Ubuntu, and has been used less on other kinds of Linux."
};

const PARAGRAPHS: [&str; 5] = [
    "A free, layered image editor, written in Rust with egui.",
    "Photogon is its own program. It is not made by or connected to any other image editor, and it does not claim to match one pixel for pixel.",
    "Items marked (basic) in the menus are simpler than the name suggests; hover over one to see what it does.",
    TRIED,
    "Keep copies of your pictures. What is still UNTESTED is listed in docs/DETAILS.md where the source is.",
];

const TERMS: [&str; 2] = [
    "Copyright (C) 2026 Lulu005DEV",
    "This is free software: you may use, change and share it under the GNU General Public License, version 3. It comes with ABSOLUTELY NO WARRANTY.",
];

pub fn show(app: &PhotogonApp, ctx: &Context) -> Outcome {
    let page = Id::unique("licenses in the about window");
    let mut open: bool = ctx.data(|d| d.get_temp(page)).unwrap_or(false);
    let mut close = false;
    let modal = Modal::new(Id::unique("about")).show(ctx, |ui| {
        if open {
            open = !licenses::show(ui);
            return;
        }
        ui.set_width(440.0);
        front(app, ui);
        close = last_line(ui, |ui| {
            let ok = ui.button("OK").clicked();
            open = ui.button("Licenses…").clicked();
            ok
        });
    });
    let close = close || modal.should_close();
    ctx.data_mut(|d| d.insert_temp(page, open && !close));
    if close { Outcome::Close } else { Outcome::Keep }
}

fn front(app: &PhotogonApp, ui: &mut Ui) {
    ui.heading("About Photogon");
    ui.add_space(6.0);
    ui.strong(format!("Photogon {}", env!("CARGO_PKG_VERSION")));
    ui.add_space(6.0);
    for text in PARAGRAPHS {
        ui.label(text);
        ui.add_space(4.0);
    }
    ui.add_space(4.0);
    TERMS.into_iter().for_each(|text| {
        ui.label(text);
    });
    ui.hyperlink_to(HOME, format!("https://{HOME}"));
    if let Some(config) = &app.config {
        ui.add_space(4.0);
        ui.weak(format!("Settings folder: {}", config.dir().display()));
    }
}
