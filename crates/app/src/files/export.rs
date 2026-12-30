//! Exporting flat files: the Export window's choices, and Quick Export.

use std::path::Path;

use egui::Context;
use photogon_core::io::sizes::{Size, export_sizes};
use photogon_core::io::{self, ExportFormat, Options};

use super::{Filter, file_name};
use crate::app::PhotogonApp;
use crate::settings::ExportKind;

/// The Save dialog's type list entry for a format.
fn filter_of(format: ExportFormat) -> Filter {
    match format {
        ExportFormat::Png => ExportKind::Png,
        ExportFormat::Tiff => ExportKind::Tiff,
        ExportFormat::Exr => ExportKind::Exr,
        ExportFormat::Hdr => ExportKind::Hdr,
        ExportFormat::Jpeg(_) => ExportKind::Jpeg,
        ExportFormat::WebpLossy(_) | ExportFormat::WebpLossless => ExportKind::Webp,
        ExportFormat::Gif => ExportKind::Gif,
        ExportFormat::Bmp => ExportKind::Bmp,
        ExportFormat::Tga => ExportKind::Tga,
        ExportFormat::Avif(_) => ExportKind::Avif,
        ExportFormat::Pdf => ExportKind::Pdf,
        ExportFormat::Svg => ExportKind::Svg,
        ExportFormat::GifAnimated => ExportKind::GifAnimated,
        ExportFormat::WebpAnimatedLossy(_) | ExportFormat::WebpAnimatedLossless => {
            ExportKind::WebpAnimated
        }
    }
    .filter()
}

impl PhotogonApp {
    pub(super) fn export_tab(
        &mut self,
        ctx: &Context,
        parent: Option<&eframe::Frame>,
        id: u64,
        format: ExportFormat,
        options: Options,
        sizes: Vec<Size>,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        tab.finish_gesture();
        let doc = tab.doc.clone();
        let suggested = Path::new(&tab.name).with_extension(format.extension());
        let Some(path) = self
            .picker
            .save(parent, &file_name(&suggested), &[filter_of(format)])
        else {
            return;
        };
        self.write_export(ctx, doc, path, format, options, sizes, "Exported");
    }

    /// Writes one file in the Quick Export format. It goes next to the saved
    /// document, named after it; a document that was never saved (or a setting
    /// that asks every time) gets the Save dialog instead.
    pub(super) fn quick_export(&mut self, ctx: &Context, parent: Option<&eframe::Frame>, id: u64) {
        let quick = self.settings.quick_export.clone();
        let format = quick.format();
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        tab.finish_gesture();
        let doc = tab.doc.clone();
        let stem = Path::new(&tab.name)
            .file_stem()
            .map_or_else(|| "export".into(), |s| s.to_string_lossy().into_owned());
        let beside = tab
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(|dir| dir.join(&stem).with_extension(format.extension()))
            // Never write over the file the document came from.
            .filter(|target| tab.path.as_deref() != Some(target.as_path()));
        let chosen = match beside.filter(|_| !quick.ask) {
            Some(path) => path,
            None => {
                let suggested = format!("{stem}.{}", format.extension());
                let Some(path) = self.picker.save(parent, &suggested, &[filter_of(format)]) else {
                    return;
                };
                path
            }
        };
        let options = Options {
            metadata: quick.kind.keeps_metadata().into(),
            ..Options::default()
        };
        self.write_export(
            ctx,
            doc,
            chosen,
            format,
            options,
            Vec::new(),
            "Quick exported",
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn write_export(
        &mut self,
        ctx: &Context,
        doc: photogon_core::Document,
        path: std::path::PathBuf,
        format: ExportFormat,
        options: Options,
        sizes: Vec<Size>,
        verb: &'static str,
    ) {
        let label = format!("Exporting {}", file_name(&path));
        self.jobs.spawn(ctx, label, move || {
            let result = if sizes.is_empty() {
                io::export_with(&doc, &path, format, options)
                    .map(|notes| (vec![path.clone()], notes))
            } else {
                let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
                let stem = path
                    .file_stem()
                    .map_or_else(|| "export".into(), |s| s.to_string_lossy().into_owned());
                export_sizes(&doc, &folder, &stem, format, options, &sizes)
                    .map(|done| (done.files, done.notes))
            };
            Box::new(move |app: &mut PhotogonApp| match result {
                Ok((files, notes)) => {
                    app.status = match files.as_slice() {
                        [one] => format!("{verb} {}", file_name(one)),
                        many => format!("{verb} {} files", many.len()),
                    };
                    app.warn(verb, notes);
                }
                Err(e) => app.warn("Could not export", vec![e.to_string()]),
            })
        });
    }
}
