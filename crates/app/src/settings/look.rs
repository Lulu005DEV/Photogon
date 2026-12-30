//! How the interface looks and what it shows by itself.

use egui::Context;
use serde::{Deserialize, Serialize};

use crate::theme::{self, Highlight, Shade};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookPrefs {
    pub theme: Shade,
    pub highlight: Highlight,
    /// The Contextual Task Bar under the picture.
    pub task_bar: bool,
    /// Groups of tools open when the pointer rests on them.
    pub hover_groups: bool,
}

impl Default for LookPrefs {
    fn default() -> Self {
        Self {
            theme: Shade::default(),
            highlight: Highlight::default(),
            task_bar: true,
            hover_groups: true,
        }
    }
}

impl LookPrefs {
    pub fn apply(&self, ctx: &Context) {
        theme::apply_with(ctx, self.theme, self.highlight);
    }
}
