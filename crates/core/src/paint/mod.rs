//! Painting: brush strokes, flood fill, gradients and colour sampling.

pub mod abr;
mod art_history;
mod brush;
mod carried;
mod clone;
mod clone_warp;
mod dab;
mod dab_color;
mod dynamics;
mod effect;
pub mod fill;
pub(crate) mod flood;
pub mod gradient;
mod heal;
mod inpaint;
pub mod library;
mod magic_erase;
pub mod mask;
mod mask_effect;
pub mod mask_image;
mod mask_png;
mod meeting;
mod mixer;
mod onto;
pub mod parts;
mod patch;
mod pen;
mod pose;
pub mod preset;
mod red_eye;
mod rng;
mod sample;
mod scope;
mod similar;
mod similar_kinds;
mod smear;
mod smooth;
mod special;
#[cfg(test)]
mod special_tests;
mod spot;
mod spray;
mod stroke;
mod stroke_compose;
mod stroke_dab;
mod stroke_kit;
mod stroke_place;
mod tip_shape;
pub mod tips;
mod trail;
mod wells;

pub use art_history::{ArtKind, ArtStroke, ArtStyle};
pub use brush::{BrushSettings, Place};
pub use clone::CloneSource;
pub use clone_warp::Warp;

pub use effect::{Effect, Tonal};
pub(crate) use heal::shifts as heal_shifts;
pub use heal::{heal, heal_onto};
pub use inpaint::{
    Adapt, FillTo, Filler, Inpaint, Refill, Refilled, Rotation, inpaint, inpaint_onto, refill,
    sampling_area,
};
pub use magic_erase::magic_erase;
pub use mask_effect::through_mask;
pub use mask_image::{BrushImages, Mask, texture_of};

pub use mixer::{Mixer, Mixing};
pub use onto::{HealMode, Onto};
pub use parts::{
    ColourDynamics, Control, Driven, Dual, Dynamics, Meeting, Scatter, Symmetry, Texture, TipKind,
    Turning,
};
pub use patch::{
    PatchHow, PatchMode, content_move, content_move_with, patch, patch_pattern, patch_with,
};
pub use pen::Pen;
pub use pose::Pose;
pub use red_eye::red_eye;
pub use sample::{SIZES as SAMPLE_SIZES, sample_color, sample_own, sample_scoped};
pub use scope::{SampleFrom, Scope};
pub use similar::Similar;
pub use similar_kinds::{Limits, Sampling};
pub use smear::{Carry, Smear};
pub use smooth::Smooth;
pub use spot::{SpotType, spot_heal};
pub use stroke::Stroke;
pub use stroke_kit::{StrokeKit, StrokeMode};
pub use wells::Wells;

use crate::blend::BlendMode;
use crate::depth::Px;
use crate::doc::{Document, LayerId, LayerKind};
use crate::geom::IRect;
use crate::space::Lay;

/// True if pixels of this layer can be painted on directly: it is a visible
/// pixel layer and "lock image pixels" is off.
pub fn can_paint(doc: &Document, id: LayerId) -> bool {
    doc.is_shown(id)
        && doc
            .layer(id)
            .is_some_and(|l| !l.props.locks.pixels && matches!(l.props.kind, LayerKind::Raster))
}

/// How strongly the selection allows editing at each pixel of `rect`.
pub(crate) fn selection_weights(doc: &Document, rect: IRect) -> Vec<u8> {
    match &doc.selection {
        Some(selection) => selection.read_rect(rect),
        None => vec![255; rect.area()],
    }
}

/// `src` laid over `dst` at `amount` (0..1), mixed the way `mode` says. `lay`
/// is the picture's own way of mixing (`Document::lay`).
pub(crate) fn blend_with(dst: Px, src: Px, amount: f32, (mode, lay): (BlendMode, Lay)) -> Px {
    if mode == BlendMode::Normal {
        return blend_pixel(dst, src, amount);
    }
    lay(dst, [src[0], src[1], src[2], src[3] * amount], mode)
}

/// `src` drawn over `dst` with extra coverage `amount` (0..1).
pub(crate) fn blend_pixel(dst: Px, src: Px, amount: f32) -> Px {
    let sa = src[3] * amount;
    if sa <= 0.0 {
        return dst;
    }
    let da = dst[3];
    let out_a = sa + da * (1.0 - sa);
    let mix = |i: usize| (src[i] * sa + dst[i] * da * (1.0 - sa)) / out_a;
    [mix(0), mix(1), mix(2), out_a]
}
