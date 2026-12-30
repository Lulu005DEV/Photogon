//! Each painting tool keeps its own brush pictures, as it keeps its own
//! settings: a leaf chosen for the Eraser does not turn up in the Brush.

use std::collections::BTreeMap;

use photogon_core::paint::BrushImages;

use super::Tool;
use super::tool_presets::{self as presets, ToolPreset};
use crate::app::PhotogonApp;

/// The name a tool preset keeps its brush under, beside the settings.
const BRUSH: &str = "brush_preset";

/// What a tool that is not in use left behind.
#[derive(Clone, Default)]
pub struct Held {
    images: BrushImages,
    chosen: Option<String>,
}

impl PhotogonApp {
    /// The brush each tool last chose, by the tool's name.
    pub(crate) fn brush_names(&self) -> BTreeMap<String, String> {
        let held = self.tools.held.iter();
        let mut names: BTreeMap<String, String> = held
            .filter_map(|(tool, h)| Some(((*tool).to_owned(), h.chosen.clone()?)))
            .collect();
        if let Some(name) = &self.brushes.chosen {
            names.insert(self.tools.held_by.label().to_owned(), name.clone());
        }
        names
    }

    /// Finds the pictures of the brushes named in the settings again.
    pub(crate) fn restore_brushes(&mut self) {
        for (tool, name) in self.settings.tool_brushes.clone() {
            let (Some(tool), Some(brush)) = (Tool::from_label(&tool), self.brushes.find(&name))
            else {
                continue;
            };
            let images = brush.images.clone();
            if tool == self.tools.held_by {
                self.tools.images = images;
                self.brushes.chosen = Some(name);
            } else {
                let chosen = Some(name);
                let held = Held { images, chosen };
                self.tools.held.insert(tool.label(), held);
            }
        }
    }

    /// Hands the pictures over when another painting tool has been chosen.
    pub fn sync_brush(&mut self) {
        let tool = self.tools.current;
        if tool == self.tools.held_by || self.tools.brush_mut().is_none() {
            return;
        }
        let next = self.tools.held.remove(&tool.label()).unwrap_or_default();
        let left = Held {
            images: std::mem::replace(&mut self.tools.images, next.images),
            chosen: std::mem::replace(&mut self.brushes.chosen, next.chosen),
        };
        let before = self.tools.held_by.label();
        self.tools.held.insert(before, left);
        self.tools.held_by = tool;
    }

    /// The tool's settings as a preset, with the name of its brush.
    pub fn capture_tool(&mut self, tool: Tool, name: &str) -> ToolPreset {
        self.sync_brush();
        let mut preset = presets::capture(tool, &self.tools.options, name);
        let brush = self
            .brushes
            .chosen
            .clone()
            .filter(|_| tool == self.tools.held_by && self.tools.images.tip.is_some());
        if let Some(brush) = brush {
            preset.values.insert(BRUSH.to_owned(), brush.into());
        }
        preset
    }

    /// Brings a preset back for the current tool. False if it does not fit.
    pub fn use_tool_preset(&mut self, preset: &ToolPreset) -> bool {
        self.sync_brush();
        if !presets::apply(preset, &mut self.tools.options) {
            self.status = format!("The preset “{}” no longer fits this version.", preset.name);
            return false;
        }
        let name = preset.values.get(BRUSH).and_then(|v| v.as_str());
        if let Some(brush) = name.and_then(|n| self.brushes.find(n)).cloned() {
            self.tools.images = brush.images;
            self.brushes.chosen = Some(brush.name);
        }
        true
    }
}
