//! Preset files of Photoshop: gradients (.grd), patterns (.pat), styles
//! (.asl), shapes (.csh), swatches (.aco, .ase, .act), curves (.acv) and
//! levels (.alv). Brushes (.abr) are read in `paint::abr`.
//!
//! The layouts are those Adobe publishes in "Photoshop File Formats", and for
//! the ones it leaves out Tonton Pixel's descriptions and the MIT-licensed
//! ag-psd (for .csh and .ase).

mod colors;
mod curves;
mod gradients;
mod shapes;
mod styles;

pub use curves::{curves, levels};

use crate::doc::LayerEffects;
use crate::fill::Pattern;
use crate::fill::library::NamedRamp;
use crate::fill::swatches::Swatch;
use crate::vector::custom::CustomShape;

/// The endings of the files `read` knows.
pub const ENDINGS: [&str; 7] = ["grd", "pat", "asl", "csh", "aco", "ase", "act"];

/// A style and the patterns it uses, which its effects name by number.
pub struct Style {
    pub name: String,
    pub effects: LayerEffects,
    pub patterns: Vec<Pattern>,
}

/// What a file held.
pub enum Presets {
    Gradients(Vec<NamedRamp>),
    Patterns(Vec<Pattern>),
    Styles(Vec<Style>),
    Shapes(Vec<CustomShape>),
    Swatches(Vec<Swatch>),
}

impl Presets {
    pub fn count(&self) -> usize {
        match self {
            Self::Gradients(v) => v.len(),
            Self::Patterns(v) => v.len(),
            Self::Styles(v) => v.len(),
            Self::Shapes(v) => v.len(),
            Self::Swatches(v) => v.len(),
        }
    }
}

/// Reads a file by its ending. Damaged ones give what can be read of them.
pub fn read(bytes: &[u8], ending: &str) -> Result<Presets, String> {
    let made = match ending.to_ascii_lowercase().as_str() {
        "grd" => Presets::Gradients(gradients::read(bytes)?),
        "pat" => Presets::Patterns(gradients::patterns(bytes)?),
        "asl" => Presets::Styles(styles::read(bytes)?),
        "csh" => Presets::Shapes(shapes::read(bytes)?),
        "aco" => Presets::Swatches(colors::aco(bytes)?),
        "ase" => Presets::Swatches(colors::ase(bytes)?),
        "act" => Presets::Swatches(colors::act(bytes)?),
        _ => return Err("That is no preset file Photogon knows.".into()),
    };
    if made.count() == 0 {
        return Err("Nothing in that file could be read.".into());
    }
    Ok(made)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
