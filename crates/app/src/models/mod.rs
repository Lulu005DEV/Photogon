//! The optional trained models: which of them are here, downloading them,
//! and handing them to the tools. Without any, every tool works the way it
//! did before there were models.

pub(crate) mod edge;
pub mod fetching;
pub mod fill;
pub mod find;
pub mod finder;
mod growing;
pub mod offer;
pub mod page;
mod under;

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use egui::Context;
use photogon_ai::{Kit, Model, Store};
use serde::{Deserialize, Serialize};

use crate::app::PhotogonApp;
use crate::commands::Command;

/// How long a model that nobody uses stays in memory.
const REST: Duration = Duration::from_secs(120);

/// What is remembered about the models.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelPrefs {
    /// Tools use the models that are here.
    pub on: bool,
    /// A tool that could use a model that is not here offers to download it.
    pub ask: bool,
}

impl Default for ModelPrefs {
    fn default() -> Self {
        Self {
            on: true,
            ask: true,
        }
    }
}

#[derive(Default)]
pub struct Models {
    /// `None` when there is no folder to keep them in.
    kit: Option<Arc<Kit>>,
    here: HashSet<Model>,
    /// The ones the person did not want, until the program ends.
    declined: HashSet<Model>,
    pub(crate) fetching: Option<fetching::Fetching>,
    pub(crate) finder: finder::Finder,
}

impl Models {
    pub fn in_folder(folder: Option<std::path::PathBuf>) -> Self {
        let mut models = Self {
            kit: folder.map(|f| Arc::new(Kit::new(Store::new(f)))),
            ..Self::default()
        };
        models.look();
        models
    }

    /// Looks which models are here.
    pub(crate) fn look(&mut self) {
        let has = |m: &Model| self.kit.as_ref().is_some_and(|k| k.store.has(*m));
        self.here = Model::ALL.into_iter().filter(has).collect();
    }

    pub fn is_here(&self, model: Model) -> bool {
        self.here.contains(&model)
    }

    pub fn store(&self) -> Option<&Store> {
        self.kit.as_ref().map(|k| &k.store)
    }
}

/// The model that makes a command better.
pub fn helps(command: Command) -> Option<Model> {
    match command {
        Command::SelectSubject | Command::RemoveBackground => Some(Model::Subject),
        Command::SelectSky => Some(Model::Object),
        _ => None,
    }
}

/// The model that makes a tool better.
pub fn helps_tool(tool: crate::tools::Tool) -> Option<Model> {
    match tool {
        crate::tools::Tool::ObjectSelect => Some(Model::Object),
        crate::tools::Tool::Remove => Some(Model::Fill),
        _ => None,
    }
}

impl PhotogonApp {
    /// The models, if this one is here and may be used.
    pub fn model(&self, model: Model) -> Option<Arc<Kit>> {
        let usable = self.settings.models.on && self.models.is_here(model);
        self.models.kit.clone().filter(|_| usable)
    }

    /// Asks whether to download a model that is not here. True when it asked;
    /// `then` runs once the question is answered.
    pub(crate) fn offer_model(&mut self, model: Model, then: Option<Command>) -> bool {
        let prefs = self.settings.models;
        let may = prefs.on && prefs.ask && self.models.kit.is_some();
        if !may || self.models.is_here(model) || self.models.declined.contains(&model) {
            return false;
        }
        if self.models.fetching.is_some() {
            // It is on its way already, or another one is.
            return false;
        }
        self.dialog = Some(crate::dialogs::Dialog::Model(offer::Offer::new(
            model, then,
        )));
        true
    }

    /// A name without its "(basic)" where a model does the work.
    pub fn plain_name(&self, name: &'static str, model: Option<Model>) -> &'static str {
        match model {
            Some(m) if self.model(m).is_some() => name.trim_end_matches(" (basic)"),
            _ => name,
        }
    }

    /// Takes what came in, and puts models to sleep that are not used.
    pub(crate) fn tend_models(&mut self, ctx: &Context) {
        self.poll_fetching(ctx);
        self.poll_finder();
        if let Some(kit) = &self.models.kit {
            kit.rest(REST);
            if kit.is_awake() {
                ctx.request_repaint_after(REST + Duration::from_secs(1));
            }
        }
    }
}
