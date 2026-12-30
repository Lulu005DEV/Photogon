//! Camera Raw: developing a raw photo, or any layer. Settings are in
//! `settings` (with `knobs` and `masks`); `Plan` works out what a set of them
//! needs once, and `Plan::render` any part of the result at any size.
//!
//! All formulas are Photogon's own or public ones. The sliders have the names
//! and ranges people know; the results were not measured against another
//! program's.

mod apply;
mod area;
mod auto;
mod block;
mod color;
mod curve;
mod detail;
mod finish;
mod found;
mod glow;
pub mod knobs;
mod last;
mod light;
mod looks;
pub mod masks;
mod parts;
mod plan;
pub mod presets;
mod repair;
mod sample;
pub mod scopes;
pub mod settings;
mod source;
mod space;
mod tone;
mod upright;
mod warp;
mod weigh;
pub mod white;
mod xmp;
mod xmp_names;

pub use apply::{apply_to_layer, layer_source};
pub use auto::{auto, balanced};
pub use block::Block;
pub use color::mixer_of;
pub use curve::regions;
pub use found::{FOUND_SIDE, Found, What};
pub use knobs::{KNOBS, Knob, Knobs};
pub use masks::{Mask, MaskPart, Place, Shape, Stroke};
pub use plan::{Plan, Repaired};
pub use repair::found;
pub use settings::{
    Crop, Curve, Develop, Geometry, Glow, GlowKind, Grading, Lut, Optics, PointColor, Repair,
    RepairKind, Wheel,
};
pub use source::{Level, Source};
pub use space::{FROM_SRGB, TO_SRGB, decode, encode, lch, oklab, times};
pub use warp::Warp;
pub use weigh::Weigher;
pub use xmp::{Snapshot, beside, path_beside, save_beside, snapshots_beside};
