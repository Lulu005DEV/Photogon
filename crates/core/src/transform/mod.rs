//! Geometry changes to layers and the whole image.

mod carry;
mod crop;
mod crop_fill;
mod crop_turned;
mod deform;
mod facets;
mod facets_mesh;
mod image;
mod kernel;
mod lattice;
mod lattice_hand;
mod layer;
mod mesh;
mod mesh_build;
mod mesh_carry;
mod perspective;
mod perspective_crop;
mod photos;
mod planes;
mod resample;
mod scale_content;
mod scale_image;
mod seam;
mod selected;
mod straight;
mod trim;
mod upscale;

pub(crate) use carry::carry_masks;
pub use crop::{crop, shift_plane};
pub use crop_turned::{TurnedCrop, crop_turned};
pub use deform::Deform;
pub use facets::Facets;
pub use image::{Turn, resize_image, rotate_image, turn_image, turn_layer};
pub use kernel::Kernel;
pub use lattice::Lattice;
pub use layer::{
    free_transform, free_transform_all, refresh, transform_bounds, transform_bounds_whole,
    transform_layer, transform_selected_copy, transform_selection,
};
pub use mesh::Mesh;
pub use mesh_build::{
    Grid, Pin, grid_mesh, grid_point, identity_grid, perspective_mesh, puppet_mesh, puppet_point,
    quad_mesh,
};
pub use perspective::{Quad, straight_size};
pub(crate) use perspective::{is_convex as is_four_sided, solve as solve_corners};
pub use perspective_crop::perspective_crop;
pub use photos::{crop_photos, find_photos};
pub use planes::{premultiply, transform_mask, transform_plane, unpremultiply};
pub use resample::{Quality, mapped_rect, resample};
pub use scale_content::{Carving, scale_content};
pub use scale_image::{Method, detail_mask, scale_image};
pub use seam::seam_resize;
pub use trim::{TrimBasis, TrimSides, reveal_all, trim_image, trim_rect};
pub use upscale::upscale;
