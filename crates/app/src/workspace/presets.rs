//! The workspaces that come with Photogon, and the ones you save.

use serde::{Deserialize, Serialize};

use super::layout::{Column, Group, Layout, MIN_ICONS, PanelId as P};

pub const ESSENTIALS: &str = "Essentials";
pub const MINIMAL: &str = "Minimal";
pub const BUILT_IN: [&str; 5] = [ESSENTIALS, MINIMAL, "Painting", "Photography", "Typography"];

/// A wide column at the window's edge and a narrow column of icons beside it.
fn arrange(wide: &[(&[P], f32)], icons: &[&[P]]) -> Layout {
    let wide = wide.iter().map(|(tabs, h)| Group::new(tabs, *h)).collect();
    // Opened from its icon, a group is as high as its tallest panel would be
    // in a window of its own.
    let high = |tabs: &[P]| {
        let heights = tabs.iter().map(|p| p.float_size()[1]);
        heights.fold(260.0, f32::max) - 26.0
    };
    let small = icons
        .iter()
        .map(|tabs| Group::new(tabs, high(tabs)))
        .collect();
    Layout {
        right: vec![
            Column {
                groups: wide,
                ..Column::default()
            },
            Column {
                icon_width: MIN_ICONS,
                icons: true,
                groups: small,
                ..Column::default()
            },
        ],
        ..Layout::empty()
    }
}

const LAYERS: (&[P], f32) = (&[P::Layers, P::Channels, P::Paths], 310.0);

/// Photoshop's own panels at the start, as its tutorials describe them:
/// three groups, and History in the column of icons. The panels of `LATER`
/// have a place there for when they are opened.
pub fn essentials() -> Layout {
    let mut all = arrange(
        &[
            (&[P::Colour, P::Swatches, P::Gradients, P::Patterns], 190.0),
            (&[P::Properties, P::Adjustments], 340.0),
            LAYERS,
        ],
        &[
            &[P::History],
            &[P::Brushes, P::BrushSettings],
            &[P::Character, P::Paragraph],
            &[P::Info],
            &[P::Actions],
        ],
    );
    for id in LATER {
        all.hide(id);
    }
    all.sanitised()
}

const LATER: [P; 6] = [
    P::Brushes,
    P::BrushSettings,
    P::Character,
    P::Paragraph,
    P::Info,
    P::Actions,
];

/// Properties over Layers, and nothing else.
fn minimal() -> Layout {
    let mut all = essentials();
    for &id in P::ALL {
        if !matches!(id, P::Properties | P::Layers) {
            all.hide(id);
        }
    }
    all.sanitised()
}

/// The layout a built-in workspace starts from, if `name` is one.
pub fn built_in(name: &str) -> Option<Layout> {
    Some(match name {
        ESSENTIALS => essentials(),
        MINIMAL => minimal(),
        "Painting" => arrange(
            &[
                (&[P::Colour, P::Swatches, P::Gradients], 230.0),
                (&[P::Brushes, P::BrushSettings, P::ToolPresets], 270.0),
                LAYERS,
            ],
            &[
                &[P::History],
                &[P::Navigator],
                &[P::Properties, P::Adjustments],
                &[P::CloneSource],
                &[P::Patterns],
            ],
        ),
        "Photography" => arrange(
            &[
                (&[P::Histogram, P::Navigator, P::Info], 190.0),
                (&[P::Adjustments, P::Properties], 340.0),
                LAYERS,
            ],
            &[
                &[P::History],
                &[P::Actions],
                &[P::Colour, P::Swatches],
                &[P::CloneSource],
                &[P::LayerComps, P::Notes],
            ],
        ),
        "Typography" => arrange(
            &[
                (&[P::Character, P::Paragraph], 260.0),
                (&[P::Properties, P::TypeStyles, P::Glyphs], 280.0),
                LAYERS,
            ],
            &[
                &[P::History],
                &[P::Colour, P::Swatches],
                &[P::Styles],
                &[P::Shapes],
                &[P::Info],
            ],
        ),
        _ => return None,
    })
}

/// The workspaces you saved, and which one is in use.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Workspaces {
    pub current: String,
    pub saved: Vec<(String, Layout)>,
}

impl Default for Workspaces {
    fn default() -> Self {
        Self {
            current: ESSENTIALS.into(),
            saved: Vec::new(),
        }
    }
}

impl Workspaces {
    pub fn is_built_in(name: &str) -> bool {
        BUILT_IN.contains(&name)
    }

    /// Every name, built-in ones first.
    pub fn names(&self) -> Vec<String> {
        let own = self.saved.iter().map(|(n, _)| n.clone());
        BUILT_IN
            .iter()
            .map(|n| (*n).to_owned())
            .chain(own)
            .collect()
    }

    /// The layout a name stands for.
    pub fn layout_of(&self, name: &str) -> Option<Layout> {
        let own = self.saved.iter().find(|(n, _)| n == name);
        own.map(|(_, l)| l.clone()).or_else(|| built_in(name))
    }

    /// Keeps `layout` under `name`. A built-in name is not allowed, so a
    /// saved workspace can never hide one that ships with the app.
    pub fn save(&mut self, name: &str, layout: &Layout) -> bool {
        let name = name.trim();
        if name.is_empty() || Self::is_built_in(name) {
            return false;
        }
        match self.saved.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = layout.clone(),
            None => self.saved.push((name.to_owned(), layout.clone())),
        }
        self.current = name.to_owned();
        true
    }

    /// Removes a saved workspace; the built-in ones stay.
    pub fn delete(&mut self, name: &str) -> bool {
        let before = self.saved.len();
        self.saved.retain(|(n, _)| n != name);
        if self.current == name {
            self.current = ESSENTIALS.into();
        }
        self.saved.len() != before
    }

    pub fn sanitised(mut self) -> Self {
        self.saved = self
            .saved
            .into_iter()
            .map(|(n, l)| (n, l.sanitised()))
            .collect();
        if !self.names().contains(&self.current) {
            self.current = ESSENTIALS.into();
        }
        self
    }
}
