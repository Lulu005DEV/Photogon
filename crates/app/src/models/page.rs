//! The page about the models in Preferences.

use egui::{ProgressBar, Ui};
use photogon_ai::Model;

use super::fetching::megabytes;
use crate::app::PhotogonApp;
use crate::files::FileRequest;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    if app.models.store().is_none() {
        ui.label("There is no folder to keep models in.");
        return;
    }
    ui.label(
        "Some tools can use models that learned from many photos. They are not part of \
         Photogon; you download the ones you want. They run on this computer, work without \
         the internet afterwards, and never send your pictures anywhere. None of them makes \
         pictures from words.",
    );
    ui.add_space(6.0);
    let prefs = &mut app.settings.models;
    ui.checkbox(&mut prefs.on, "Use downloaded models");
    ui.add_enabled_ui(prefs.on, |ui| {
        ui.checkbox(&mut prefs.ask, "Offer a download when a tool could use one");
    });
    for model in Model::ALL {
        ui.add_space(6.0);
        ui.separator();
        one(app, ui, model);
    }
    ui.add_space(6.0);
    ui.separator();
    if ui
        .button("From a File…")
        .on_hover_text("Takes a model file that you downloaded yourself")
        .clicked()
    {
        app.requests.push(FileRequest::ModelFile);
    }
}

fn one(app: &mut PhotogonApp, ui: &mut Ui, model: Model) {
    let about = model.about();
    ui.strong(about.name);
    ui.label(format!("Used by {}.", about.used_by));
    super::offer::facts(ui, model);
    let fetching = app.models.fetching.as_ref().map(|f| (f.model, f.share()));
    ui.horizontal(|ui| match fetching {
        Some((m, share)) if m == model => {
            let size = model.size();
            let here = megabytes((f64::from(share) * size as f64) as u64);
            let bar = ProgressBar::new(share).desired_width(240.0);
            ui.add(bar.text(format!("{here} of {}", megabytes(size))));
            if ui.button("Stop").clicked()
                && let Some(f) = &app.models.fetching
            {
                f.progress.stop();
            }
        }
        _ if app.models.is_here(model) => {
            ui.label("Downloaded.");
            let remove = ui.button("Remove");
            remove.widget_info(|| label(format!("Remove {}", about.name)));
            if remove.clicked() {
                remove_model(app, model);
            }
        }
        _ => {
            ui.label("Not downloaded.");
            let free = fetching.is_none();
            let download = ui.add_enabled(free, egui::Button::new("Download"));
            download.widget_info(|| label(format!("Download {}", about.name)));
            if download.clicked() {
                let ctx = ui.ctx().clone();
                app.fetch_model(&ctx, model);
            }
        }
    });
}

fn label(text: String) -> egui::WidgetInfo {
    egui::WidgetInfo::labeled(egui::Role::Button, true, text)
}

fn remove_model(app: &mut PhotogonApp, model: Model) {
    let Some(store) = app.models.store().cloned() else {
        return;
    };
    let name = model.about().name;
    let words = match store.remove(model) {
        Ok(()) => format!("{name} was removed."),
        Err(e) => format!("{name} could not be removed: {e}."),
    };
    app.models.look();
    app.notice(words);
}
