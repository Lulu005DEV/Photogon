//! Playing an action: every step on the current picture, as one undo step.

use std::collections::BTreeMap;

use egui::Context;
use photogon_core::automate::Run;

use crate::app::PhotogonApp;

impl PhotogonApp {
    /// Whether an action can be played now.
    pub fn can_play(&self) -> bool {
        self.tab().is_some()
            && !self.jobs.is_busy()
            && self.preview.is_none()
            && !self.is_recording()
    }

    pub fn play_action(&mut self, ctx: &Context, index: usize) {
        let Some(action) = self.settings.actions.get(index).cloned() else {
            return;
        };
        if !self.can_play() {
            return;
        }
        let fonts = self.fonts.clone();
        self.edit_job_try(ctx, "Play Action", move |doc| {
            let shared = fonts.shared();
            let vars = BTreeMap::new();
            let with = Run {
                fonts: &shared,
                vars: &vars,
                cancel: None,
            };
            let mut notes = Vec::new();
            for step in &action.steps {
                let more = step
                    .run(doc, &with)
                    .map_err(|e| format!("\"{}\", {}: {e}", action.name, step.label()))?;
                notes.extend(more);
            }
            Ok(notes)
        });
    }
}
