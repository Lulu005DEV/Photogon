//! The options of a flat format, asked for when a picture is first saved as
//! one: JPEG, PNG, TIFF, WebP and PDF.

use crate::widgets::Slider;
use egui::{Context, Ui};
use photogon_core::io::{JpegStyle, PdfPage, PngLevel, SaveKind, SaveTarget, TiffPacking};

use super::export::Estimate;
use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::color_picker::solid_box;
use crate::files::SaveJob;

pub struct SaveOptions {
    job: SaveJob,
    pub target: SaveTarget,
    /// The document has layers a TIFF could keep.
    layers: bool,
    estimate: Estimate,
}

impl SaveOptions {
    pub fn new(job: SaveJob, target: SaveTarget, layers: bool) -> Self {
        Self {
            job,
            target,
            layers,
            estimate: Estimate::default(),
        }
    }
}

/// Photoshop's names for steps on the scale of 0 to 12.
fn quality_name(q: u8) -> &'static str {
    match q {
        0..=4 => "Low",
        5..=7 => "Medium",
        8..=9 => "High",
        _ => "Maximum",
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut SaveOptions) -> Outcome {
    let Some(tab) = app.tabs.iter().find(|t| t.id == d.job.tab) else {
        return Outcome::Close;
    };
    if let (SaveKind::Jpeg | SaveKind::Webp, Some(format)) = (d.target.kind, d.target.format()) {
        d.estimate
            .update(ctx, &tab.doc, format, &[d.target.options]);
    }
    let title = match d.target.kind {
        SaveKind::Jpeg => "JPEG Options",
        SaveKind::Png => "PNG Format Options",
        SaveKind::Tiff => "TIFF Options",
        SaveKind::Pdf => "Save PDF",
        _ => "WebP Options",
    };
    let choice = frame(ctx, title, "OK", |ui| match d.target.kind {
        SaveKind::Jpeg => jpeg(ui, d),
        SaveKind::Png => png(ui, &mut d.target),
        SaveKind::Tiff => tiff(ui, d),
        SaveKind::Pdf => pdf(ui, &mut d.target),
        _ => webp(ui, d),
    });
    match choice {
        Some(true) => {
            app.write_save(ctx, d.job.clone(), d.target);
            Outcome::Close
        }
        Some(false) => {
            app.stop_closing();
            Outcome::Close
        }
        None => Outcome::Keep,
    }
}

fn jpeg(ui: &mut Ui, d: &mut SaveOptions) {
    let t = &mut d.target;
    ui.horizontal(|ui| {
        ui.label("Matte");
        solid_box(ui, "Matte color", &mut t.options.matte)
            .on_hover_text("What see-through parts are laid on");
    });
    ui.strong("Image Options");
    ui.horizontal(|ui| {
        let label = ui.label("Quality");
        ui.add(Slider::new(&mut t.quality, 0..=12))
            .labelled_by(label.id);
        ui.label(quality_name(t.quality));
    });
    ui.weak("Small file                    Large file");
    ui.add_space(4.0);
    ui.strong("Format Options");
    for (style, name, tip) in [
        (
            JpegStyle::Standard,
            "Baseline (\"Standard\")",
            "Every program can read it",
        ),
        (
            JpegStyle::Optimized,
            "Baseline Optimized",
            "Tables made for this picture: a little smaller",
        ),
        (
            JpegStyle::Progressive,
            "Progressive",
            "Comes into view in a few passes while it loads",
        ),
    ] {
        ui.radio_value(&mut t.options.jpeg, style, name)
            .on_hover_text(tip);
    }
    ui.add_space(4.0);
    ui.weak(d.estimate.text(0));
}

fn png(ui: &mut Ui, t: &mut SaveTarget) {
    for (level, name) in [
        (PngLevel::Fast, "Large file size (fastest saving)"),
        (PngLevel::Medium, "Medium file size (medium saving)"),
        (PngLevel::Small, "Smallest file size (slowest saving)"),
    ] {
        ui.radio_value(&mut t.options.png, level, name);
    }
    ui.weak("The pixels are the same with each of them.");
}

fn tiff(ui: &mut Ui, d: &mut SaveOptions) {
    let o = &mut d.target.options;
    ui.strong("Image Compression");
    for (packing, name) in [
        (TiffPacking::None, "None"),
        (TiffPacking::Lzw, "LZW"),
        (TiffPacking::Zip, "ZIP"),
    ] {
        ui.radio_value(&mut o.tiff, packing, name);
    }
    ui.add_space(4.0);
    ui.strong("Layers");
    ui.add_enabled_ui(d.layers, |ui| {
        ui.checkbox(&mut o.tiff_layers, "Save layers (makes the file bigger)")
            .on_hover_text("Photogon and programs that read Photoshop's layers open them again. Others see the flat picture.");
    });
    if d.layers && !o.tiff_layers {
        ui.weak("Without them the file holds one flat picture.");
    }
}

/// The settings of a PDF: the standard, the bleed and the crop marks.
pub fn standard(ui: &mut Ui, page: &mut PdfPage) {
    ui.horizontal(|ui| {
        let label = ui.label("Standard");
        let combo = egui::ComboBox::from_id_salt("pdf-standard")
            .selected_text(if page.x4 { X4 } else { "None" })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut page.x4, false, "None");
                ui.selectable_value(&mut page.x4, true, X4);
            });
        combo.response.labelled_by(label.id).on_hover_text(
            "PDF/X-4 is for printers: the file names the press its colors are meant for",
        );
    });
    ui.horizontal(|ui| {
        let label = ui.label("Bleed");
        let field = egui::DragValue::new(&mut page.bleed).range(0.0..=50.0);
        ui.add(field.speed(0.1).suffix(" mm"))
            .labelled_by(label.id)
            .on_hover_text(
                "How much of the picture is cut off on every side. Make the canvas that much \
                 larger than the finished page",
            );
        ui.checkbox(&mut page.crop_marks, "Crop Marks")
            .on_hover_text("Lines round the picture that show where to cut");
    });
}

const X4: &str = "PDF/X-4";

fn pdf(ui: &mut Ui, t: &mut SaveTarget) {
    standard(ui, &mut t.options.pdf);
    ui.weak("One page with the flat picture. CMYK, Lab, gray and spot colors stay what they are.");
}

fn webp(ui: &mut Ui, d: &mut SaveOptions) {
    ui.horizontal(|ui| {
        let label = ui.label("Quality");
        ui.add(Slider::new(&mut d.target.webp, 0..=100))
            .labelled_by(label.id);
    });
    ui.weak("100 keeps every pixel as it is.");
    ui.weak(d.estimate.text(0));
}
