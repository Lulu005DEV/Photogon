//! File > Open As: a file whose name does not say, or says wrongly, what it
//! is.

use std::path::PathBuf;

use egui::Context;
use photogon_core::io::{ImportOptions, heic};

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::files::file_name;
use crate::widgets::ComboBox;

/// The kinds to choose from, by an ending that stands for each.
const KINDS: [(&str, &str); 8] = [
    (
        "picture",
        if heic::ON_THIS_SYSTEM {
            "JPEG, PNG, TIFF, GIF, WebP, BMP, HDR, EXR, HEIC"
        } else {
            "JPEG, PNG, TIFF, GIF, WebP, BMP, HDR, EXR"
        },
    ),
    ("psd", "Photoshop"),
    ("photogon", "Photogon project"),
    ("pdf", "PDF (basic)"),
    ("svg", "SVG"),
    ("dng", "Camera RAW (basic)"),
    ("avif", "AVIF"),
    ("tga", "Targa"),
];

pub struct OpenAs {
    path: PathBuf,
    kind: &'static str,
}

impl OpenAs {
    /// Starts with what the file's first bytes say it is.
    pub fn new(path: PathBuf) -> Self {
        let mut head = [0u8; 8];
        let read = std::fs::File::open(&path)
            .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
            .unwrap_or(0);
        let kind = match &head[..read] {
            h if h.starts_with(b"8BPS") => "psd",
            h if h.starts_with(b"%PDF") => "pdf",
            h if h.starts_with(b"<svg") || h.starts_with(b"<?xml") => "svg",
            _ => "picture",
        };
        Self { path, kind }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut OpenAs) -> Outcome {
    let choice = frame(ctx, "Open As", "Open", |ui| {
        ui.weak(file_name(&d.path));
        let now = KINDS.iter().find(|k| k.0 == d.kind).map_or("", |k| k.1);
        ComboBox::from_label("Open as")
            .selected_text(now)
            .width(200.0)
            .show_ui(ui, |ui| {
                for (kind, name) in KINDS {
                    ui.selectable_value(&mut d.kind, kind, name);
                }
            });
    });
    match choice {
        Some(true) => {
            let options = ImportOptions {
                kind: Some(d.kind),
                ..ImportOptions::default()
            };
            app.open_with(ctx, d.path.clone(), options);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
