//! Classical image segmentation for the selection tools. Nothing here uses a
//! trained model: it is edge following, region growing, graph cuts, filters
//! and colour heuristics, so it fails on images that defeat those ideas. The
//! program uses models in its place where the person has downloaded them.

mod banded_cut;
mod color_model;
mod colour_range;
mod cutout;
pub(crate) mod exact;
mod focus;
mod grabcut;
mod guided;
mod image;
mod known;
mod magnetic;
mod matte;
mod maxflow;
pub(crate) mod object_edge;
mod pieces;
mod refine;
mod region;
pub(crate) mod rim;
mod salient;
mod settle;
mod sky;
mod sky_edge;
mod sky_leaves;
mod sky_presets;
mod sky_replace;
mod soft_edge;
mod stroke_cut;
mod subject;
mod visible;

pub use colour_range::{Range, colour_range};
pub use cutout::{cut_out_box, grow_region_scaled};
pub use focus::{focus_area, sharpness};
pub use grabcut::{GrabCut, Hint, box_hints, grabcut};
pub use guided::guided_filter;
pub use image::{Image, edge_strength};
pub use magnetic::{Lasso, LassoSettings};
pub use matte::{Fit, Fitted, decontaminate, fit};
pub use object_edge::exact_object;
pub use pieces::without_crumbs;
pub use refine::{Refine, refine};
pub use region::{RegionSettings, grow_region};
pub use sky::find_sky;
pub use sky_presets::{SkyPreset, render_preset};
pub use sky_replace::{SkySettings, refine_sky, replace_found_sky, replace_sky};
pub use soft_edge::take_soft_edge;
pub use subject::find_subject;
pub use visible::stands_out;
