//! Export As: a list of sizes on the left, the finished file in the middle,
//! and its settings on the right.

mod estimate;
mod rows;
mod settings;

pub use estimate::Estimate;
pub use rows::{Mode as SizeMode, SizeRow};

use egui::{Context, Ui, vec2};
use photogon_core::io::{JpegStyle, MetaKeep, Options, PdfPage, Resize, sizes};
use photogon_core::transform::Method;

use super::PicturePane;
use super::render_job::RenderJob;
use super::{Outcome, frame_sized};
use crate::app::PhotogonApp;
use crate::files::FileRequest;
use crate::settings::ExportKind;
use rows::row_ui;

pub struct ExportSettings {
    pub kind: ExportKind,
    pub quality: u8,
    pub lossless: bool,
    pub metadata: MetaKeep,
    pub transparency: bool,
    /// PNG with at most 256 colors.
    pub smaller: bool,
    pub pdf: PdfPage,
    pub srgb: bool,
    pub profile: bool,
    pub method: Method,
    /// The canvas around the picture; `None` is the picture's own size.
    pub canvas: Option<(u32, u32)>,
    /// One file for each row; a single row is written under the chosen name.
    pub rows: Vec<SizeRow>,
    pub estimate: Estimate,
    /// The row on show in the middle.
    pub shown: usize,
    pub job: Box<RenderJob>,
    pub pane: Box<PicturePane>,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            kind: ExportKind::Png,
            quality: 90,
            lossless: false,
            metadata: MetaKeep::None,
            transparency: true,
            smaller: false,
            pdf: PdfPage::default(),
            srgb: true,
            profile: false,
            method: Method::Automatic,
            canvas: None,
            rows: vec![SizeRow::original()],
            estimate: Estimate::default(),
            shown: 0,
            job: Box::default(),
            pane: Box::default(),
        }
    }
}

impl ExportSettings {
    /// Files for print shops keep the picture's own colors, with the profile
    /// that says what they are. Those for screens become sRGB.
    pub fn choose(&mut self, kind: ExportKind) {
        let print = |k: ExportKind| matches!(k, ExportKind::Pdf | ExportKind::Tiff);
        if print(kind) != print(self.kind) {
            (self.srgb, self.profile) = (!print(kind), print(kind));
        }
        self.kind = kind;
    }

    pub fn format(&self) -> photogon_core::io::ExportFormat {
        self.kind.format(self.quality, self.lossless)
    }

    fn options(&self, resize: Resize) -> Options {
        let png = self.kind == ExportKind::Png;
        Options {
            metadata: if self.kind.keeps_metadata() {
                self.metadata
            } else {
                MetaKeep::None
            },
            resize,
            method: self.method,
            canvas: self.canvas,
            transparency: self.transparency || !self.kind.keeps_transparency(),
            srgb: self.srgb && self.kind.converts(),
            profile: self.profile,
            jpeg: JpegStyle::Optimized,
            smaller: self.smaller && png,
            pdf: self.pdf,
            ..Options::default()
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, settings: &mut ExportSettings) -> Outcome {
    let Some(tab) = app.tab() else {
        return Outcome::Close;
    };
    let original = (tab.doc.width, tab.doc.height);
    let has_meta = !tab.doc.info.meta.is_empty();
    let no_frames = tab.doc.extras.timeline.is_empty();
    settings.shown = settings.shown.min(settings.rows.len() - 1);
    let files: Vec<Options> = settings
        .rows
        .iter()
        .map(|r| settings.options(r.resize()))
        .collect();
    let format = settings.format();
    settings.estimate.update(ctx, &tab.doc, format, &files);
    let shown = files[settings.shown];
    settings.job.update(ctx, &tab.doc, format, shown);
    let room = ctx.content_rect().size() - vec2(110.0, 190.0);
    let (width, height) = (room.x.min(1080.0), room.y.clamp(320.0, 620.0));
    let choice = frame_sized(ctx, "Export As", "Export…", width, |ui| {
        ui.horizontal_top(|ui| {
            ui.set_height(height);
            column(ui, "export-sizes", 290.0, height, |ui| {
                sizes_ui(ui, settings, original);
            });
            ui.separator();
            let middle = (width - 290.0 - 250.0 - 60.0).max(160.0);
            ui.vertical(|ui| {
                ui.set_width(middle);
                let size = vec2(middle, height - 60.0);
                let name = "Preview of the export";
                settings.pane.show(ui, size, settings.job.picture(), name);
                match &settings.job.trouble {
                    Some(why) => ui.colored_label(ui.visuals().warn_fg_color, why),
                    None => ui.weak("How the file looks when it is opened again."),
                };
            });
            ui.separator();
            column(ui, "export-settings", 250.0, height, |ui| {
                settings::show(ui, settings, original, has_meta);
                if settings.kind.is_animated() && no_frames {
                    ui.weak(
                        "This picture has no animation frames yet, so the file will hold one \
                         frame. Make frames in the Timeline panel (Window menu).",
                    );
                }
            });
        });
    });
    match choice {
        Some(true) => {
            request(app, settings);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn column(ui: &mut Ui, id: &str, width: f32, height: f32, add: impl FnOnce(&mut Ui)) {
    ui.push_id(id, |ui| {
        ui.vertical(|ui| {
            ui.set_width(width);
            egui::ScrollArea::vertical()
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink([false, false])
                .show(ui, add);
        });
    });
}

fn sizes_ui(ui: &mut Ui, settings: &mut ExportSettings, original: (u32, u32)) {
    ui.strong("Scale All");
    let several = settings.rows.len() > 1;
    let mut remove = None;
    for n in 0..settings.rows.len() {
        let text = settings.estimate.text(n);
        if several {
            let here = settings.shown == n;
            let name = format!("Show size {}", n + 1);
            if ui.radio(here, name).clicked() {
                settings.shown = n;
            }
        }
        if row_ui(ui, n, &mut settings.rows[n], original, several, &text) {
            remove = Some(n);
        }
        ui.add_space(6.0);
    }
    if let Some(n) = remove {
        settings.rows.remove(n);
    }
    if ui.button("Add another size").clicked() {
        settings.rows.push(SizeRow::half());
        settings.shown = settings.rows.len() - 1;
    }
    if settings.rows.len() > 1 {
        let all: Vec<_> = settings.rows.iter().map(SizeRow::size).collect();
        match sizes::names("name", settings.format(), &all) {
            Ok(names) => {
                ui.weak(format!(
                    "You will choose one name; the files are {} in that folder.",
                    names.join(", ")
                ));
            }
            Err(e) => {
                ui.colored_label(ui.visuals().warn_fg_color, e.to_string());
            }
        }
    }
}

fn request(app: &mut PhotogonApp, settings: &ExportSettings) {
    let Some(tab) = app.tab().map(|t| t.id) else {
        return;
    };
    let (options, sizes) = match settings.rows.as_slice() {
        [only] => (settings.options(only.resize()), Vec::new()),
        rows => (
            settings.options(Resize::Original),
            rows.iter().map(SizeRow::size).collect(),
        ),
    };
    app.requests.push(FileRequest::Export {
        tab,
        format: settings.format(),
        options,
        sizes,
    });
}
