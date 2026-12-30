//! Preferences > Type: what new text layers start with.

use serde::{Deserialize, Serialize};

/// Words that mean nothing, to see how text will look. From Cicero, 45 BC.
const AREA: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod \
     tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud \
     exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat.";
const POINT: &str = "Lorem Ipsum";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Placeholder {
    /// New text layers are filled with it, ready to be typed over.
    pub fill: bool,
    /// For text started with a click; empty is the standard text.
    pub point: String,
    /// For text in a box; empty is the standard text.
    pub area: String,
}

impl Default for Placeholder {
    fn default() -> Self {
        Self {
            fill: true,
            point: String::new(),
            area: String::new(),
        }
    }
}

impl Placeholder {
    pub const STANDARD: [&str; 2] = [POINT, AREA];

    pub fn text(&self, boxed: bool) -> &str {
        let (own, standard) = if boxed {
            (&self.area, AREA)
        } else {
            (&self.point, POINT)
        };
        if own.trim().is_empty() { standard } else { own }
    }
}
