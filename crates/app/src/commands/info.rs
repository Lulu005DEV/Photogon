//! File > File Info: what the document says about itself.

use photogon_core::Document;
use photogon_core::io::meta::exif;
use photogon_core::mode::ColorMode;
use photogon_core::units::Unit;

use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, FileInfo};

/// One line per fact, for a message dialog.
pub fn lines(doc: &Document, name: &str) -> Vec<String> {
    let dpi = f64::from(doc.info.dpi);
    let (w, h) = (doc.width, doc.height);
    let size = |unit: Unit| (unit.from_pixels(w, dpi), unit.from_pixels(h, dpi));
    let (inches, cm) = (size(Unit::Inches), size(Unit::Centimetres));
    let mut out = vec![
        name.to_owned(),
        format!("{w} × {h} pixels, {} bits per channel", doc.depth.bits()),
        format!("Color mode: {}", mode_text(&doc.info.mode)),
        format!("Resolution: {dpi:.0} pixels/inch"),
        format!(
            "Print size: {:.2} × {:.2} in ({:.1} × {:.1} cm)",
            inches.0, inches.1, cm.0, cm.1
        ),
    ];
    out.push(profile_text(doc));
    let meta = &doc.info.meta;
    if meta.is_empty() {
        out.push("No photo metadata".into());
    }
    for (label, bytes) in [
        ("EXIF", &meta.exif),
        ("XMP", &meta.xmp),
        ("IPTC", &meta.iptc),
    ] {
        if !bytes.is_empty() {
            out.push(format!("{label}: {} bytes", bytes.len()));
        }
    }
    out.extend(
        exif::summary(&meta.exif)
            .into_iter()
            .map(|(label, value)| format!("    {label}: {value}")),
    );
    out
}

fn profile_text(doc: &Document) -> String {
    let (profile, instead) = match doc.info.mode {
        ColorMode::Lab => return "Color profile: none (Lab needs none)".into(),
        ColorMode::Multichannel => return "Color profile: none".into(),
        ColorMode::Cmyk => (doc.press_profile(), "the working CMYK"),
        _ => (Some(doc.profile()), "sRGB"),
    };
    match (&doc.info.icc, profile) {
        (Some(icc), Some(p)) => format!(
            "Color profile: {} (embedded, {} bytes)",
            p.description(),
            icc.len()
        ),
        _ => format!("Color profile: none (treated as {instead})"),
    }
}

fn mode_text(mode: &ColorMode) -> String {
    match mode {
        ColorMode::Indexed(p) => {
            format!("{} ({} colors)", mode.label(), p.len())
        }
        other => other.label().to_owned(),
    }
}

impl PhotogonApp {
    pub(super) fn run_file_info(&mut self) {
        self.dialog = FileInfo::new(self).map(|d| Dialog::FileInfo(Box::new(d)));
    }

    /// Photogon has no print window of its own.
    pub(super) fn say_how_to_print(&mut self) {
        let lines = [
            "Photogon does not print by itself.",
            "Choose File > Export > Export As, pick PDF, and print that file from a PDF reader or a browser.",
            "Bleed and crop marks for a print shop are among the settings of the PDF.",
            "Image > Image Size without Resample sets how large it will be on paper.",
        ];
        self.dialog = Some(Dialog::Message {
            title: "Print".into(),
            lines: lines.map(String::from).to_vec(),
        });
    }
}
