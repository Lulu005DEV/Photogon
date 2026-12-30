//! Rulers, guides, the grid and snapping: how they are shown and what snaps.
//! Like Photoshop these belong to the interface, not to a document, so they are
//! kept in the settings file. (The guides themselves are saved in the project.)

use photogon_core::snap::{Grid, SnapTo};
use photogon_core::units::Unit;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GuideSettings {
    pub rulers: bool,
    pub ruler_unit: Unit,
    pub show_guides: bool,
    pub lock_guides: bool,
    pub show_grid: bool,
    pub grid: Grid,
    /// Snapping as a whole, and what it snaps to.
    pub snap: bool,
    pub snap_to: SnapTo,
    pub smart_guides: bool,
    /// View > Extras: whether any of these helpers show at all.
    pub extras: bool,
    pub show: Shown,
}

/// The entries of View > Show that have no switch of their own elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shown {
    pub layer_edges: bool,
    pub selection_edges: bool,
    pub target_path: bool,
    pub notes: bool,
    pub slices: bool,
    pub pixel_grid: bool,
}

impl Default for Shown {
    fn default() -> Self {
        Self {
            layer_edges: false,
            selection_edges: true,
            target_path: true,
            notes: true,
            slices: true,
            pixel_grid: true,
        }
    }
}

impl Default for GuideSettings {
    fn default() -> Self {
        Self {
            rulers: false,
            ruler_unit: Unit::Pixels,
            show_guides: true,
            lock_guides: false,
            show_grid: false,
            grid: Grid::default(),
            snap: true,
            // Guides and the grid are what people ask for; the others are
            // there to be switched on in View > Snap To.
            snap_to: SnapTo {
                guides: true,
                grid: true,
                layers: false,
                slices: false,
                bounds: false,
            },
            smart_guides: false,
            extras: true,
            show: Shown::default(),
        }
    }
}

impl GuideSettings {
    pub fn guides_shown(&self) -> bool {
        self.extras && self.show_guides
    }

    pub fn grid_shown(&self) -> bool {
        self.extras && self.show_grid
    }

    /// Whether one of `Shown` is on screen: `f` picks it.
    pub fn shows(&self, f: impl Fn(&Shown) -> bool) -> bool {
        self.extras && f(&self.show)
    }

    /// What snapping looks at right now: nothing with Snap off, and guides
    /// or the grid only while they are shown.
    pub fn active(&self) -> SnapTo {
        if !self.snap {
            return SnapTo {
                guides: false,
                grid: false,
                layers: false,
                slices: false,
                bounds: false,
            };
        }
        SnapTo {
            guides: self.snap_to.guides && self.guides_shown(),
            grid: self.snap_to.grid && self.grid_shown(),
            // Smart Guides line up with layers whether or not Layers is on.
            layers: self.snap_to.layers || self.smart_guides,
            ..self.snap_to
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guides_and_grid_snap_only_while_shown_and_nothing_with_snap_off() {
        let mut s = GuideSettings::default();
        assert!(s.active().guides && !s.active().grid);
        s.show_grid = true;
        assert!(s.active().grid);
        s.show_guides = false;
        assert!(!s.active().guides);
        s.snap = false;
        assert!(!s.active().bounds);
        assert!(!s.active().grid && !s.active().layers);
    }

    #[test]
    fn smart_guides_bring_layers_in_even_when_layers_is_off() {
        let mut s = GuideSettings::default();
        assert!(!s.active().layers);
        s.smart_guides = true;
        assert!(s.active().layers);
    }

    #[test]
    fn older_settings_files_get_the_defaults() {
        let s: GuideSettings = serde_json::from_str("{}").unwrap_or_default();
        assert_eq!(s, GuideSettings::default());
        let partly: GuideSettings = serde_json::from_str(r#"{"rulers": true}"#).unwrap_or_default();
        assert!(partly.rulers && partly.snap);
    }
}
