//! Layer > Quick Export Layer as PNG: the chosen layers and groups, each
//! trimmed to what it holds.

use egui::Context;
use photogon_core::automate::Target;
use photogon_core::io::{ExportFormat, Options, Parts, PartsJob, export_parts, export_with};

use super::file_name;
use crate::app::PhotogonApp;

impl PhotogonApp {
    pub(super) fn quick_export_layers(
        &mut self,
        ctx: &Context,
        parent: Option<&eframe::Frame>,
        id: u64,
    ) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return;
        };
        tab.finish_gesture();
        let doc = tab.doc.clone();
        let what = Parts::Picked(tab.targets());
        let parts = doc.parts(what.clone());
        if let [(name, part)] = parts.as_slice() {
            let Some(one) = doc.part(*part, true) else {
                self.status = format!("{name} has nothing in it.");
                return;
            };
            let name = photogon_core::io::part_names("", std::slice::from_ref(name));
            let name = name
                .first()
                .map_or("Layer", |n| n.trim_start_matches("0000_"));
            let filter = [("PNG", &["png"][..])];
            let Some(path) = self.picker.save(parent, &format!("{name}.png"), &filter) else {
                return;
            };
            self.jobs.spawn(ctx, "Quick Export", move || {
                let options = Options::default();
                let result = export_with(&one, &path, ExportFormat::Png, options);
                Box::new(move |app: &mut PhotogonApp| match result {
                    Ok(_) => app.status = format!("Quick exported {}", file_name(&path)),
                    Err(e) => app.warn("Could not export", vec![e.to_string()]),
                })
            });
            return;
        }
        let Some(folder) = self.picker.open_folder(parent) else {
            return;
        };
        let job = PartsJob {
            what,
            trimmed: true,
            prefix: String::new(),
            target: Target::Image(ExportFormat::Png),
            options: Options::default(),
        };
        self.jobs.spawn(ctx, "Quick Export", move || {
            let result = export_parts(&doc, &folder, &job);
            Box::new(move |app: &mut PhotogonApp| match result {
                Ok(done) => app.status = format!("Quick exported {} files", done.files.len()),
                Err(e) => app.warn("Could not export", vec![e.to_string()]),
            })
        });
    }
}
