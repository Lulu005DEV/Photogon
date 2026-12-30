//! Photogon core: document model, tiled storage, compositing, tools, filters and
//! file formats. This crate has no user-interface dependencies.

pub mod adjust;
pub mod automate;
pub mod blend;
pub mod calc;
pub mod cms;
pub mod color;
pub mod color_spaces;
pub mod composite;
pub mod depth;
pub mod develop;
pub mod doc;
pub mod fill;
pub mod filter;
pub mod geom;
pub mod history;
pub mod io;
pub mod mode;
pub mod paint;
mod rows;
pub mod segment;
pub mod select;
pub mod snap;
pub mod space;
pub mod stacking;
pub mod text;
pub mod tile;
pub mod transfer;
pub mod transform;
pub mod units;
pub mod vanish;
pub mod vector;

pub use color::Rgba8;
pub use depth::{Depth, Px};
pub use doc::{Document, Layer, LayerId, LayerKind, LayerProps};
pub use geom::IRect;
pub use tile::rest;
pub use tile::{Pixels, Plane, TILE, TileCoord};
