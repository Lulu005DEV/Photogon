//! Artboards to Files, Layer Comps to Files and Layers to Files: one file for
//! each, in a folder.

use std::path::PathBuf;

use crate::widgets::Slider;
use egui::{ComboBox, Context, TextEdit, Ui};
use photogon_core::io::{Options, Parts, PartsJob, export_parts};

use super::batch::{Kind, Out};
use super::{Outcome, frame_sized, stem};
use crate::app::PhotogonApp;
use crate::settings::ExportKind;

pub struct ToFiles {
    pub what: Parts,
    pub folder: Option<PathBuf>,
    pub prefix: String,
    pub trimmed: bool,
    pub transparency: bool,
    pub out: Out,
    note: Option<&'static str>,
}

impl ToFiles {
    pub fn new(app: &PhotogonApp, what: Parts) -> Option<Self> {
        let tab = app.tab()?;
        Some(Self {
            trimmed: matches!(what, Parts::Layers { .. } | Parts::Picked(_)),
            what,
            folder: tab
                .path
                .as_deref()
                .and_then(std::path::Path::parent)
                .map(PathBuf::from),
            prefix: stem(&tab.name).to_owned(),
            transparency: true,
            out: Out::new(Kind::Image(ExportKind::Png)),
            note: None,
        })
    }

    /// The chosen layers and groups, each as a file.
    pub fn for_picked(app: &PhotogonApp) -> Option<Self> {
        Self::new(app, Parts::Picked(app.tab()?.targets()))
    }

    fn title(&self) -> &'static str {
        match self.what {
            Parts::Artboards => "Artboards to Files",
            Parts::Comps => "Layer Comps to Files",
            Parts::Layers { .. } => "Layers to Files",
            Parts::Picked(_) => "Export Layers",
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut ToFiles) -> Outcome {
    let Some(count) = app.tab().map(|t| t.doc.parts(d.what.clone()).len()) else {
        return Outcome::Close;
    };
    match frame_sized(ctx, d.title(), "Run", 420.0, |ui| body(app, ui, d, count)) {
        Some(true) if d.folder.is_none() => {
            d.note = Some("Choose a folder first.");
            Outcome::Keep
        }
        Some(true) if count == 0 => {
            d.note = Some("There is nothing to write.");
            Outcome::Keep
        }
        Some(true) => {
            run(app, ctx, d);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn body(app: &mut PhotogonApp, ui: &mut Ui, d: &mut ToFiles, count: usize) {
    ui.strong("Destination");
    ui.horizontal(|ui| {
        let chosen = d
            .folder
            .as_ref()
            .map_or("No folder yet".to_owned(), |f| f.display().to_string());
        ui.add(egui::Label::new(chosen).truncate());
        if ui.button("Browse…").clicked()
            && let Some(folder) = app.picker.open_folder(None)
        {
            d.folder = Some(folder);
            d.note = None;
        }
    });
    ui.horizontal(|ui| {
        let label = ui.label("File Name Prefix");
        ui.add(TextEdit::singleline(&mut d.prefix).desired_width(220.0))
            .labelled_by(label.id);
    });
    if let Parts::Layers { visible_only } = &mut d.what {
        ui.checkbox(visible_only, "Visible Layers Only");
    }
    ui.separator();
    ui.strong("File Type");
    ComboBox::from_id_salt("to-files-kind")
        .height(420.0)
        .selected_text(d.out.kind.label())
        .show_ui(ui, |ui| {
            for kind in Kind::all() {
                ui.selectable_value(&mut d.out.kind, kind, kind.label());
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "File Type"));
    if d.out.kind.has_quality() {
        ui.add(Slider::new(&mut d.out.quality, 1..=100).text("Quality"));
    }
    if matches!(d.out.kind, Kind::Image(k) if k.keeps_transparency()) {
        ui.checkbox(&mut d.transparency, "Transparency")
            .on_hover_text("Off: see-through parts become white");
    }
    if matches!(d.what, Parts::Layers { .. } | Parts::Picked(_)) {
        ui.checkbox(&mut d.trimmed, "Trim Layers").on_hover_text(
            "Cuts the empty edges off each file. Off: every file has the canvas's size",
        );
    }
    ui.separator();
    match count {
        1 => ui.label("1 file will be written."),
        n => ui.label(format!("{n} files will be written.")),
    };
    ui.weak("A file of the same name in the folder is replaced.");
    if let Some(note) = d.note {
        ui.colored_label(ui.visuals().warn_fg_color, note);
    }
}

fn run(app: &mut PhotogonApp, ctx: &Context, d: &ToFiles) {
    let (Some(folder), Some(tab)) = (d.folder.clone(), app.tab_mut()) else {
        return;
    };
    tab.finish_gesture();
    let doc = tab.doc.clone();
    let job = PartsJob {
        what: d.what.clone(),
        trimmed: d.trimmed,
        prefix: d.prefix.trim().to_owned(),
        target: d.out.target(),
        options: Options {
            transparency: d.transparency,
            ..Options::default()
        },
    };
    let title = d.title();
    app.jobs.spawn(ctx, title, move || {
        let result = export_parts(&doc, &folder, &job);
        Box::new(move |app: &mut PhotogonApp| match result {
            Ok(done) => {
                app.status = format!("{title}: {} files written", done.files.len());
                app.warn("Exported", done.notes);
            }
            Err(e) => app.warn("Could not write the files", vec![e.to_string()]),
        })
    });
}
