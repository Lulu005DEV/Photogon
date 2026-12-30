//! Connecting the settings file to the running app.

use egui::Context;

use super::{Config, Keymap, Settings};
use crate::app::PhotogonApp;
use crate::tools::Tool;

impl PhotogonApp {
    /// Reads the settings file (if there is a folder for it) and applies it.
    pub(crate) fn load_settings(&mut self, ctx: &Context, config: Option<Config>) {
        let start_note = config.as_ref().and_then(|c| c.note().map(str::to_owned));
        let note = config.as_ref().and_then(|c| {
            let (settings, note) = Settings::load(c);
            self.settings = settings;
            note
        });
        let (library, brush_notes) =
            crate::brushes::BrushLibrary::load(config.as_ref().map(|c| c.dir().join("brushes")));
        self.brushes = library;
        let (gradients, gradient_notes) = crate::gradients::GradientLibrary::load(
            config.as_ref().map(|c| c.dir().join("gradients")),
        );
        self.gradients = gradients;
        let (patterns, pattern_notes) = crate::patterns::PatternLibrary::load(
            config.as_ref().map(|c| c.dir().join("patterns")),
        );
        self.patterns = patterns;
        let (swatches, swatch_notes) =
            crate::swatches::SwatchLibrary::load(config.as_ref().map(|c| c.dir().to_path_buf()));
        self.swatches = swatches;
        let (type_styles, style_notes) = crate::text_styles::TextStyleLibrary::load(
            config.as_ref().map(|c| c.dir().to_path_buf()),
        );
        self.type_styles = type_styles;
        let (shapes, shape_notes) = crate::shape_library::ShapeLibrary::load(
            config.as_ref().map(|c| c.dir().to_path_buf()),
        );
        self.shapes = shapes;
        let models = config.as_ref().map(|c| c.models_dir().clone());
        self.models = crate::models::Models::in_folder(models);
        self.config = config;
        self.keymap = Keymap::from_saved(&self.settings.shortcuts);
        self.tools.options = self.settings.tools.clone();
        self.restore_brushes();
        // The first time there is no last tool, and Move is selected.
        if let Some(tool) = Tool::from_label(&self.settings.last_tool) {
            self.tools.current = tool;
        }
        self.foreground = self.settings.foreground;
        self.background = self.settings.background;
        self.settings.look.apply(ctx);
        let mut color_notes = Vec::new();
        if self.settings.color != Default::default() {
            color_notes = self.settings.color.put_to_use();
        }
        self.saved_settings = self.settings_json();
        // One dialog holds both, since a second would replace the first.
        let notes: Vec<String> = start_note
            .into_iter()
            .chain(note)
            .chain(color_notes)
            .chain(brush_notes)
            .chain(gradient_notes)
            .chain(pattern_notes)
            .chain(swatch_notes)
            .chain(style_notes)
            .chain(shape_notes)
            .collect();
        self.warn("Settings", notes);
    }

    /// Takes the live tool options, colours and shortcuts into the settings.
    fn settings_json(&mut self) -> String {
        self.settings.tools = self.tools.lasting_options();
        self.settings.tool_brushes = self.brush_names();
        self.tools
            .current
            .label()
            .clone_into(&mut self.settings.last_tool);
        self.settings.foreground = self.foreground;
        self.settings.background = self.background;
        self.settings.shortcuts = self.keymap.to_saved();
        self.settings.to_json()
    }

    /// Writes the settings file if anything changed since it was last written.
    pub fn sync_settings(&mut self) {
        let json = self.settings_json();
        if json == self.saved_settings {
            return;
        }
        // A failure is reported once; the next change tries again.
        self.saved_settings = json;
        if let Some(config) = &self.config
            && let Err(e) = self.settings.save(config)
        {
            self.status = format!("Could not save settings: {e}");
        }
    }

    /// Gives every open document the undo limit from the settings.
    pub fn apply_history_limit(&mut self) {
        let limit = self.settings.history_limit;
        self.tabs
            .iter_mut()
            .for_each(|t| t.history.set_limit(limit));
    }

    /// Puts a file at the top of the Open Recent list.
    pub fn remember_file(&mut self, path: &std::path::Path) {
        self.settings.remember(path);
    }
}
