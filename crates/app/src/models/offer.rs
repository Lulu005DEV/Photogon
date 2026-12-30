//! The question whether to download a model, and how the download goes.

use egui::{Context, Id, Modal, ProgressBar, Ui};
use photogon_ai::Model;
use photogon_ai::fetch::Failed;

use super::fetching::{Fetching, megabytes};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::dialogs::{Outcome, given_up, last_line};
use crate::files::FileRequest;

pub struct Offer {
    pub model: Model,
    /// What the person wanted to do.
    then: Option<Command>,
    failed: Option<String>,
    never: bool,
    done: bool,
}

/// What the person decided in one frame.
enum Choice {
    Download,
    Stop,
    Hide,
    Cancel,
    Later,
    File,
}

impl Offer {
    pub fn new(model: Model, then: Option<Command>) -> Self {
        Self {
            model,
            then,
            failed: None,
            never: false,
            done: false,
        }
    }

    pub(super) fn ended(&mut self, end: Result<(), Failed>) {
        match end {
            Ok(()) => self.done = true,
            Err(Failed::Stopped) => {}
            Err(e) => self.failed = Some(e.to_string()),
        }
    }
}

/// What a model does better, and what is done without it.
fn why(model: Model) -> &'static str {
    match model {
        Model::Subject => {
            "This works much better with a model that has learned what people, animals and \
             things look like. Without it, Photogon goes by color and edges."
        }
        Model::Object => {
            "This works much better with a model that has learned where objects begin and end. \
             It also finds the object under the pointer. Without it, Photogon goes by color and \
             edges."
        }
        Model::Fill => {
            "This works much better with a model that has learned how pictures go on: lines, \
             walls and streets continue behind what you remove. Without it, Photogon puts the \
             place together from pieces of the photo."
        }
    }
}

/// The facts about a model.
pub(super) fn facts(ui: &mut Ui, model: Model) {
    let about = model.about();
    egui::Grid::new(("model facts", about.name))
        .num_columns(2)
        .show(ui, |ui| {
            let mut row = |name: &str, value: &str| {
                ui.weak(name);
                ui.label(value);
                ui.end_row();
            };
            row("Download", &megabytes(model.size()));
            row(
                "Memory at work",
                &format!("up to {:.1} GB", about.memory as f32 / 1000.0),
            );
            row("License", about.licence);
            ui.weak("Made by");
            ui.hyperlink_to(about.page.trim_start_matches("https://"), about.page);
            ui.end_row();
        });
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, offer: &mut Offer) -> Outcome {
    if offer.done {
        if let Some(command) = offer.then {
            app.run(ctx, command);
        }
        return Outcome::Close;
    }
    let name = offer.model.about().name;
    let share = app.models.fetching.as_ref().map(Fetching::share);
    let mut choice = None;
    let modal = Modal::new(Id::unique("model offer")).show(ctx, |ui| {
        ui.set_width(430.0);
        ui.heading(format!("Download {name}?"));
        ui.add_space(6.0);
        ui.label(why(offer.model));
        ui.add_space(6.0);
        facts(ui, offer.model);
        ui.add_space(6.0);
        ui.label("It runs on this computer. Your pictures are not sent anywhere.");
        ui.add_space(6.0);
        if let Some(share) = share {
            let size = offer.model.size();
            let here = megabytes((share as f64 * size as f64) as u64);
            ui.add(ProgressBar::new(share).text(format!("{here} of {}", megabytes(size))));
        } else if let Some(e) = &offer.failed {
            ui.colored_label(ui.visuals().warn_fg_color, format!("It did not work: {e}."));
        } else {
            ui.checkbox(&mut offer.never, "Don't ask again");
        }
        last_line(ui, |ui| {
            let mut button = |ui: &mut Ui, text: &str, what: Choice| {
                if ui.button(text).clicked() {
                    choice = Some(what);
                }
            };
            if share.is_some() {
                button(ui, "Stop", Choice::Stop);
                button(ui, "Continue in Background", Choice::Hide);
                return;
            }
            button(ui, "Cancel", Choice::Cancel);
            button(ui, "Not Now", Choice::Later);
            button(ui, "From a File…", Choice::File);
            let again = offer.failed.is_some();
            let text = if again { "Try Again" } else { "Download" };
            button(ui, text, Choice::Download);
        });
    });
    if given_up(&modal) {
        // Escape does nothing at all, not even in the simple way.
        choice = Some(if share.is_some() {
            Choice::Hide
        } else {
            Choice::Cancel
        });
    }
    answer(app, ctx, offer, choice)
}

fn answer(
    app: &mut PhotogonApp,
    ctx: &Context,
    offer: &mut Offer,
    choice: Option<Choice>,
) -> Outcome {
    match choice {
        None => Outcome::Keep,
        Some(Choice::Download) => {
            offer.failed = None;
            app.fetch_model(ctx, offer.model);
            Outcome::Keep
        }
        Some(Choice::Stop) => {
            if let Some(f) = &app.models.fetching {
                f.progress.stop();
            }
            Outcome::Keep
        }
        Some(Choice::Hide | Choice::Cancel) => Outcome::Close,
        Some(Choice::File) => {
            app.requests.push(FileRequest::ModelFile);
            Outcome::Close
        }
        Some(Choice::Later) => {
            app.models.declined.insert(offer.model);
            if offer.never {
                app.settings.models.ask = false;
            }
            // What was asked for still happens, without the model.
            if let Some(command) = offer.then {
                app.run(ctx, command);
            }
            Outcome::Close
        }
    }
}
