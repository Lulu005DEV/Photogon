//! The patterns of saved styles. A style only has their numbers; the tiles are
//! in the pattern library, by name, and come along into a picture.

use std::collections::HashMap;

use photogon_core::doc::LayerEffects;
use photogon_core::fill::{Pattern, PatternRef};

use crate::app::PhotogonApp;
use crate::settings::styles::StylePreset;

impl PhotogonApp {
    /// Saves a style of the front picture, and its patterns in the library.
    pub(crate) fn keep_style(&mut self, name: String, effects: LayerEffects) -> Option<String> {
        let ids = effects.pattern_ids();
        let all = self.tab().map(|t| t.doc.extras.patterns.clone());
        let mut used = all.unwrap_or_default();
        used.retain(|p| ids.contains(&p.id));
        self.keep_style_with(name, effects, used)
    }

    /// The same with the patterns its effects speak of. Returns a note if one
    /// could not be written to disk.
    pub(crate) fn keep_style_with(
        &mut self,
        name: String,
        effects: LayerEffects,
        used: Vec<Pattern>,
    ) -> Option<String> {
        let mut note = None;
        let mut patterns = Vec::new();
        for mut tile in used {
            let known = |p: &&Pattern| p.name == tile.name;
            let own = self.patterns.saved.iter().find(known);
            if own.is_some_and(|p| p.pixels != tile.pixels) {
                tile.name = self.patterns.free_name(&tile.name);
            }
            patterns.push((tile.id, tile.name.clone()));
            if own.is_none_or(|p| p.pixels != tile.pixels) {
                note = note.or(self.patterns.add(tile));
            }
        }
        self.settings.keep_style(StylePreset {
            name,
            effects,
            patterns,
        });
        note
    }

    /// The tiles of a saved style, with the numbers it has for them.
    pub(crate) fn style_tiles(&self, style: &StylePreset) -> Vec<Pattern> {
        let tile = |(id, name): &(u32, String)| {
            let found = self.patterns.saved.iter().find(|p| p.name == *name)?;
            Some(Pattern {
                id: *id,
                ..found.clone()
            })
        };
        style.patterns.iter().filter_map(tile).collect()
    }

    /// The style for the front picture, which gets the patterns it lacks.
    pub(crate) fn bring_style(&mut self, style: &StylePreset) -> LayerEffects {
        let tiles = self.style_tiles(style);
        let mut effects = style.effects.clone();
        if tiles.is_empty() {
            return effects;
        }
        // With the Layer Style window open, the picture as it was before gets
        // them too: OK starts from that one.
        if let Some(before) = &mut self.preview {
            for tile in &tiles {
                let _ = before.base.use_pattern(tile);
            }
        }
        let Some(tab) = self.tab_mut() else {
            return effects;
        };
        let bring = |p: &Pattern| Some((p.id, tab.doc.use_pattern(p)?));
        let new: HashMap<u32, u32> = tiles.iter().filter_map(bring).collect();
        effects.each_pattern(&mut |p| {
            if let PatternRef::Doc(id) = p
                && let Some(now) = new.get(id)
            {
                *id = *now;
            }
        });
        effects
    }
}
