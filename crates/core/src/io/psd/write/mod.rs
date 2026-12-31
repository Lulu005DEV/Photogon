//! Writing PSD and PSB files. `ag-psd` describes text and adjustments; the
//! rest of the file, its pixels included, is put together here.

mod book;
mod channel_names;
mod color;
mod common;
pub mod desc;
mod draft;
mod effects;
mod effects_bevel;
mod file;
mod fills;
mod filters;
mod filters_fx;
pub(super) mod filters_tone;
mod in_tiff;
mod inside;
mod keep;
mod layers;
mod levels;
mod modes;
mod moments;
pub mod out;
pub mod pack;
mod paths;
mod record;
mod resources;
mod shape;
mod smart;
mod smart_layer;
mod whole;

use super::fx::Notes;

pub use book::{unique, write_tile};
pub use channel_names::names as channel_names;
pub use file::bytes;
pub use in_tiff::for_tiff;
pub use modes::{choice as blend_choice, named as blend_named};
pub use out::Out;
pub use resources::only_paths;

/// A tagged block that belongs to a layer or to the whole file.
pub type Block = ([u8; 4], Vec<u8>);
