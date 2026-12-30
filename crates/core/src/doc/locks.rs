//! Layer protection and organising marks: locks, links and colour labels.

use serde::{Deserialize, Serialize};

/// What editing is blocked on a layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Locks {
    /// Painting may not change which pixels are transparent.
    pub transparency: bool,
    /// Nothing may change the layer's pixels.
    pub pixels: bool,
    /// The layer may not be moved.
    pub position: bool,
}

impl Locks {
    pub const ALL: Self = Self {
        transparency: true,
        pixels: true,
        position: true,
    };

    pub fn all(self) -> bool {
        self == Self::ALL
    }

    pub fn any(self) -> bool {
        self != Self::default()
    }

    /// Locks everything, or clears every lock.
    pub fn set_all(&mut self, on: bool) {
        *self = if on { Self::ALL } else { Self::default() };
    }
}

/// Colour labels, in the order PSD files use them. 0 means no label.
pub const LABEL_NAMES: [&str; 8] = [
    "None", "Red", "Orange", "Yellow", "Green", "Blue", "Violet", "Gray",
];

/// Display colours for labels 1 to 7.
pub const LABEL_COLORS: [[u8; 3]; 8] = [
    [0, 0, 0],
    [220, 72, 64],
    [232, 140, 52],
    [224, 196, 64],
    [96, 176, 88],
    [76, 140, 224],
    [152, 104, 212],
    [150, 150, 156],
];
