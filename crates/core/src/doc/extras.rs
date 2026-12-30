//! Document-wide settings that are not layers: the shared light, the patterns
//! defined in this document and the saved layer comps.

use serde::{Deserialize, Serialize};

use super::comps::LayerComp;
use super::marks::Marks;
use super::smart::Source;
use crate::fill::Pattern;

/// The light that effects with "use global light" share.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Light {
    /// Degrees anticlockwise from the right, where the light comes from.
    pub angle: f32,
    /// Degrees above the surface, 0 to 90.
    pub altitude: f32,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            angle: 120.0,
            altitude: 30.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Extras {
    pub light: Light,
    pub patterns: Vec<Pattern>,
    pub next_pattern: u32,
    pub comps: Vec<LayerComp>,
    pub next_comp: u32,
    /// Originals kept by smart objects.
    pub sources: Vec<Source>,
    pub next_source: u32,
    /// Slices, samplers, the ruler, notes and counts.
    pub marks: Marks,
    /// Variables and their data sets.
    pub variables: super::Variables,
    /// The frames of the animation, if there is one.
    pub timeline: super::Timeline,
    /// The planes of Vanishing Point.
    pub planes: Vec<crate::vanish::Planes>,
    /// What the PSD it came from held besides. Not saved in projects.
    pub kept: Option<super::kept::Kept>,
}

impl Extras {
    /// Pattern ids start at 1, so 0 means "none yet".
    pub fn new_pattern_id(&mut self) -> u32 {
        self.next_pattern += 1;
        self.next_pattern
    }
}

impl super::Document {
    /// The id of `tile` in this document, storing it first if the document
    /// does not have a pattern like it yet. A pattern from the library has
    /// no id of its own, so it gets one here.
    pub fn use_pattern(&mut self, tile: &Pattern) -> Option<u32> {
        let same = |p: &&Pattern| {
            p.name == tile.name && p.w == tile.w && p.h == tile.h && p.pixels == tile.pixels
        };
        if let Some(found) = self.extras.patterns.iter().find(same) {
            return Some(found.id);
        }
        self.define_pattern(&tile.name, tile.w, tile.h, tile.pixels.to_vec())
    }

    /// Stores a pattern in this document and returns its id. `None` if the
    /// size is zero or over `MAX_PATTERN`, or does not match the pixels.
    pub fn define_pattern(
        &mut self,
        name: &str,
        w: u32,
        h: u32,
        pixels: Vec<[u8; 4]>,
    ) -> Option<u32> {
        let id = self.extras.next_pattern + 1;
        let pattern = Pattern::new(id, name, w, h, pixels)?;
        self.extras.next_pattern = id;
        self.extras.patterns.push(pattern);
        Some(id)
    }
}
