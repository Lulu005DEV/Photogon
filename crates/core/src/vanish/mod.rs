//! Vanishing Point: flat surfaces of a picture as planes in space. One plane
//! is set by four corners; the others are folded off its edges at any angle.
//! A plane and what is folded off it make one sheet of paper: painting,
//! cloning and pictures are laid out on the flat sheet and follow the folds.
//!
//! The camera is worked out from the first plane: two directions that are at
//! right angles in space have only one focal length that shows them so.

mod float;
mod lay;
mod matrix;
mod paint;
mod panel;
mod sheet;

pub use float::{Float, Picture, lift};
pub use paint::{Heal, How, Tip, Work};
pub use sheet::{Panel, Sheet};

use serde::{Deserialize, Serialize};

/// Top left, top right, bottom right, bottom left, in canvas pixels.
pub type Corners = [(f64, f64); 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::Left, Self::Top, Self::Right, Self::Bottom];
}

/// A plane folded off an edge of another.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wing {
    /// Which plane: 0 is the first, 1 the first wing, and so on.
    pub on: usize,
    pub side: Side,
    /// Degrees: 0 goes on flat, 90 folds away from the viewer like the next
    /// side of a box, -90 towards the viewer like the next wall of a room.
    pub angle: f64,
    /// How far it reaches, as a part of the first plane's longer side.
    pub length: f64,
}

/// The planes of one sheet, as they are kept in the document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Planes {
    pub corners: Corners,
    #[serde(default)]
    pub wings: Vec<Wing>,
}

impl Planes {
    pub fn new(corners: Corners) -> Self {
        Self {
            corners,
            wings: Vec::new(),
        }
    }

    /// Takes out plane `i` with everything folded off it. False when that
    /// is the first one, and nothing is left.
    pub fn remove(&mut self, i: usize) -> bool {
        if i == 0 {
            return false;
        }
        let mut gone = vec![false; self.wings.len() + 1];
        gone[i] = true;
        for (k, w) in self.wings.iter().enumerate() {
            if gone.get(w.on).copied().unwrap_or(true) {
                gone[k + 1] = true;
            }
        }
        let before = |n: usize| gone[..n].iter().filter(|g| **g).count();
        let kept = self.wings.iter().enumerate().filter(|(k, _)| !gone[k + 1]);
        self.wings = kept
            .map(|(_, w)| Wing {
                on: w.on - before(w.on),
                ..*w
            })
            .collect();
        true
    }
}

#[cfg(test)]
mod tests;
