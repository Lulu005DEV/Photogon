//! Image Size and Canvas Size.

mod canvas;
mod fields;
mod fit;
mod image;
mod preview;

use egui::Context;
use photogon_core::transform::{Method, crop, scale_image};
use photogon_core::units::Unit;
use photogon_core::{IRect, Rgba8};

use super::{Outcome, frame_sized};
use crate::app::PhotogonApp;
use preview::Preview;

/// What fills the new part of a canvas on the Background layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extension {
    Foreground,
    Background,
    White,
    Black,
    Gray,
    Other,
}

pub struct SizeDialog {
    pub canvas: bool,
    /// The pixel size the dialog would produce.
    pub width: u32,
    pub height: u32,
    pub(super) original: (u32, u32),
    pub dpi: f32,
    original_dpi: f32,
    pub unit: Unit,
    /// Lengths are shown in percent of the size now instead of `unit`.
    pub percent: bool,
    /// The resolution is shown per centimetre.
    per_cm: bool,
    /// Image Size: change the pixels (on) or only the printed size (off).
    pub resample: bool,
    pub method: Method,
    /// Layer styles grow or shrink with the picture.
    pub styles: bool,
    keep_shape: bool,
    fit: Option<usize>,
    preview: Preview,
    /// Canvas Size: lengths are what is added to the size now.
    pub relative: bool,
    /// Which corner or edge stays put: 0, 1 or 2 on each axis.
    pub anchor: (i32, i32),
    pub extension: Extension,
    pub other: Rgba8,
    /// Bytes of one pixel, for the sizes in megabytes.
    bytes: f64,
}

impl SizeDialog {
    pub fn new(canvas: bool, (width, height): (u32, u32), dpi: f32, unit: Unit) -> Self {
        Self {
            canvas,
            width,
            height,
            original: (width, height),
            dpi,
            original_dpi: dpi,
            unit,
            percent: false,
            per_cm: false,
            resample: true,
            method: Method::Automatic,
            styles: true,
            keep_shape: !canvas,
            fit: None,
            preview: Preview::default(),
            relative: false,
            anchor: (1, 1),
            extension: Extension::Background,
            other: [255; 4],
            bytes: 3.0,
        }
    }

    /// The same for the picture on screen, with the preview on its middle.
    pub fn of(app: &PhotogonApp, canvas: bool) -> Option<Self> {
        let doc = &app.tab()?.doc;
        let unit = app.settings.view.dialog_unit;
        let mut d = Self::new(canvas, (doc.width, doc.height), doc.info.dpi, unit);
        let channels = if doc.info.mode.is_single_channel() {
            1.0
        } else if doc.info.mode == photogon_core::mode::ColorMode::Cmyk {
            4.0
        } else {
            3.0
        };
        d.bytes = channels
            * match doc.depth {
                photogon_core::Depth::Eight => 1.0,
                photogon_core::Depth::Sixteen => 2.0,
                photogon_core::Depth::Float => 4.0,
            };
        Some(d)
    }

    /// Whether pixel lengths are being changed.
    fn resampling(&self) -> bool {
        self.canvas || self.resample
    }

    /// The size of a picture in memory, flattened: "68.7M".
    fn megabytes(&self, (w, h): (u32, u32)) -> String {
        let k = f64::from(w) * f64::from(h) * self.bytes / 1024.0;
        match k {
            k if k >= 1024.0 * 1024.0 => format!("{:.2}G", k / 1024.0 / 1024.0),
            k if k >= 1024.0 => format!("{:.1}M", k / 1024.0),
            k => format!("{k:.1}K"),
        }
    }

    /// The canvas rectangle of the new canvas, in today's coordinates.
    pub fn new_canvas(&self) -> IRect {
        let (w, h) = (self.width as i32, self.height as i32);
        let x = (w - self.original.0 as i32) * self.anchor.0 / 2;
        let y = (h - self.original.1 as i32) * self.anchor.1 / 2;
        IRect::new(-x, -y, w, h)
    }

    fn paper(&self, app: &PhotogonApp) -> Rgba8 {
        match self.extension {
            Extension::Foreground => app.foreground,
            Extension::Background => app.background,
            Extension::White => [255; 4],
            Extension::Black => [0, 0, 0, 255],
            Extension::Gray => [128, 128, 128, 255],
            Extension::Other => self.other,
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut SizeDialog) -> Outcome {
    let choice = if dialog.canvas {
        frame_sized(ctx, "Canvas Size", "OK", 360.0, |ui| {
            dialog.canvas_body(app, ui);
        })
    } else {
        frame_sized(ctx, "Image Size", "OK", 680.0, |ui| {
            dialog.image_body(app, ui);
        })
    };
    match choice {
        Some(true) => {
            apply(app, ctx, dialog);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

/// What the status bar says when nothing was changed in the window.
const SAME: &str = "the picture has this size already.";

fn apply(app: &mut PhotogonApp, ctx: &Context, dialog: &SizeDialog) {
    let (w, h) = (dialog.width, dialog.height);
    if dialog.canvas {
        let (rect, paper) = (dialog.new_canvas(), dialog.paper(app));
        app.edit_job_missing(ctx, "Canvas Size", SAME, move |doc| {
            let usual = std::mem::replace(&mut doc.paper, paper);
            let done = crop(doc, rect, false);
            doc.paper = usual;
            done.then(Vec::new)
        });
    } else {
        let fonts = app.fonts.clone();
        let (dpi, was) = (dialog.dpi, dialog.original_dpi);
        let (method, styles) = (dialog.method, dialog.styles);
        let resize = dialog.resample && (w, h) != dialog.original;
        if resize {
            app.record(photogon_core::automate::Step::ImageSize {
                width: w,
                height: h,
                method,
                styles,
            });
        }
        app.edit_job_missing(ctx, "Image Size", SAME, move |doc| {
            let resized = resize && scale_image(doc, (w, h), method, styles, &mut fonts.library());
            let retagged = (dpi - was).abs() > 1e-3;
            if retagged {
                doc.info.dpi = dpi;
            }
            (resized || retagged).then(Vec::new)
        });
    }
    if let Some(tab) = app.tab_mut() {
        tab.view.fit_pending = true;
    }
}
