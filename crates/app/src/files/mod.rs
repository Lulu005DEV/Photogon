//! File dialogs. The reading and writing itself is in `tasks`.

mod brushes;
mod contents;
mod contours;
mod edit_job;
mod export;
mod export_layers;
mod extra;
pub mod linked;
mod lookup;
mod presets;
mod request;
mod save;
mod slices;
mod tasks;

pub use request::FileRequest;
pub use save::SaveJob;

use std::path::{Path, PathBuf};

use egui::Context;
use photogon_core::io::{heic, raw};

use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, OpenAs};

/// Name and extensions of one entry in a file dialog's type list.
pub type Filter = (&'static str, &'static [&'static str]);

/// Extensions listed under "All supported" in the Open dialog.
const IMAGE_FILES: &[&str] = &[
    "photogon", "lamina", "psd", "psb", "png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff",
    "tga", "exr", "hdr", "avif", "svg", "svgz", "pdf",
];

/// The type list of the Open dialog.
fn open_filters() -> Vec<Filter> {
    static ALL: std::sync::LazyLock<Vec<&'static str>> = std::sync::LazyLock::new(|| {
        let mut all = IMAGE_FILES.to_vec();
        all.extend_from_slice(raw::EXTENSIONS);
        if heic::ON_THIS_SYSTEM {
            all.extend_from_slice(heic::EXTENSIONS);
        }
        all
    });
    let mut list: Vec<Filter> = vec![
        ("All supported", &ALL),
        ("Photogon project", &["photogon", "lamina"]),
        ("Photoshop", &["psd", "psb"]),
        ("SVG", &["svg", "svgz"]),
        ("PDF (basic)", &["pdf"]),
        ("Camera RAW (basic)", raw::EXTENSIONS),
        ("AVIF (untested)", &["avif"]),
    ];
    if heic::ON_THIS_SYSTEM {
        list.push(("iPhone photo (HEIC)", heic::EXTENSIONS));
    }
    list
}

/// The platform's file dialogs; tests substitute their own.
pub trait FilePicker {
    fn open(&mut self, parent: Option<&eframe::Frame>) -> Option<PathBuf>;
    /// Asks for an ICC profile. Pickers that cannot ask return nothing.
    fn open_profile(&mut self, _parent: Option<&eframe::Frame>) -> Option<PathBuf> {
        None
    }
    /// Asks for a Photoshop brush file. Pickers that cannot ask return nothing.
    fn open_brushes(&mut self, _parent: Option<&eframe::Frame>) -> Option<PathBuf> {
        None
    }
    /// Asks for a `.cube` or `.3dl` colour table. Pickers that cannot ask
    /// return nothing.
    fn open_lookup(&mut self, _parent: Option<&eframe::Frame>) -> Option<PathBuf> {
        None
    }
    /// Asks for a folder. Pickers that cannot ask return nothing.
    fn open_folder(&mut self, _parent: Option<&eframe::Frame>) -> Option<PathBuf> {
        None
    }
    /// Asks for one file of the given kinds (a data table, a script, a list
    /// of actions). Pickers that cannot ask return nothing.
    fn open_kind(
        &mut self,
        _parent: Option<&eframe::Frame>,
        _filters: &[Filter],
    ) -> Option<PathBuf> {
        None
    }
    /// Asks for several pictures or documents at once.
    fn open_several(&mut self, parent: Option<&eframe::Frame>) -> Vec<PathBuf> {
        self.open(parent).into_iter().collect()
    }
    fn save(
        &mut self,
        parent: Option<&eframe::Frame>,
        name: &str,
        filters: &[Filter],
    ) -> Option<PathBuf>;
}

pub struct NativePicker;

fn dialog(parent: Option<&eframe::Frame>, filters: &[Filter]) -> rfd::FileDialog {
    let mut dialog = rfd::FileDialog::new();
    if let Some(frame) = parent {
        dialog = dialog.set_parent(frame);
    }
    for (name, extensions) in filters {
        dialog = dialog.add_filter(*name, extensions);
    }
    dialog
}

impl FilePicker for NativePicker {
    fn open(&mut self, parent: Option<&eframe::Frame>) -> Option<PathBuf> {
        dialog(parent, &open_filters()).pick_file()
    }

    fn open_profile(&mut self, parent: Option<&eframe::Frame>) -> Option<PathBuf> {
        dialog(parent, &[("ICC profile", &["icc", "icm"])]).pick_file()
    }

    fn open_brushes(&mut self, parent: Option<&eframe::Frame>) -> Option<PathBuf> {
        dialog(parent, &[("Photoshop brushes", &["abr"])]).pick_file()
    }

    fn open_lookup(&mut self, parent: Option<&eframe::Frame>) -> Option<PathBuf> {
        dialog(parent, &[("Color lookup tables", &["cube", "3dl"])]).pick_file()
    }

    fn open_folder(&mut self, parent: Option<&eframe::Frame>) -> Option<PathBuf> {
        dialog(parent, &[]).pick_folder()
    }

    fn open_kind(&mut self, parent: Option<&eframe::Frame>, filters: &[Filter]) -> Option<PathBuf> {
        dialog(parent, filters).pick_file()
    }

    fn open_several(&mut self, parent: Option<&eframe::Frame>) -> Vec<PathBuf> {
        dialog(parent, &open_filters())
            .pick_files()
            .unwrap_or_default()
    }

    fn save(
        &mut self,
        parent: Option<&eframe::Frame>,
        name: &str,
        filters: &[Filter],
    ) -> Option<PathBuf> {
        dialog(parent, filters).set_file_name(name).save_file()
    }
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| "file".into(), |n| n.to_string_lossy().into_owned())
}

impl PhotogonApp {
    /// Shows any queued file dialogs and starts the resulting work.
    pub fn run_file_requests(&mut self, ctx: &Context, parent: Option<&eframe::Frame>) {
        for request in std::mem::take(&mut self.requests) {
            match request {
                FileRequest::Open => {
                    let paths = self.picker.open_several(parent);
                    self.open_paths(ctx, paths);
                }
                FileRequest::Save { tab, choose, close } => {
                    self.save_tab(ctx, parent, tab, choose, close);
                }
                FileRequest::Export {
                    tab,
                    format,
                    options,
                    sizes,
                } => self.export_tab(ctx, parent, tab, format, options, sizes),
                FileRequest::QuickExport { tab } => self.quick_export(ctx, parent, tab),
                FileRequest::QuickExportLayers { tab } => {
                    self.quick_export_layers(ctx, parent, tab);
                }
                FileRequest::SaveCopy { tab } => self.save_copy(ctx, parent, tab),
                FileRequest::OpenAs => {
                    if let Some(path) = self.picker.open_kind(parent, &[("All files", &["*"])]) {
                        self.dialog = Some(Dialog::OpenAs(OpenAs::new(path)));
                    }
                }
                FileRequest::OpenSmart => {
                    if let Some(path) = self.picker.open(parent) {
                        self.open_smart(ctx, path);
                    }
                }
                FileRequest::ExportSlices { tab } => self.export_slices(ctx, parent, tab),
                FileRequest::ModelFile => self.adopt_model(parent),
                FileRequest::ImportBrushes => self.import_brushes(parent),
                FileRequest::ImportPresets => self.import_presets(parent),
                FileRequest::LoadContours => self.load_contours(parent),
                FileRequest::SaveContours => self.save_contours(parent),
                FileRequest::SaveLookup => self.save_lookup(parent),
                FileRequest::ExportBrushes(names) => self.export_brushes(parent, &names),
                FileRequest::Place { linked } => {
                    if let Some(path) = self.picker.open(parent) {
                        self.place_path(ctx, path, linked);
                    }
                }
                FileRequest::ReplaceContents => {
                    if let Some(path) = self.picker.open(parent) {
                        self.replace_contents(ctx, path);
                    }
                }
                FileRequest::ExportContents => self.export_contents(ctx, parent),
                FileRequest::UpdateLinked => self.update_linked(ctx),
            }
        }
    }
}
