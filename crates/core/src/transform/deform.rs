//! A change of shape that is either one affine map or a mesh, so that the
//! layer code can treat Free Transform, Distort and Warp alike.

use std::sync::Arc;

use kurbo::Affine;

use super::mesh::{Mesh, warp};
use super::resample::{Quality, resample};
use crate::geom::IRect;

#[derive(Clone, Debug, PartialEq)]
pub enum Deform {
    Affine(Affine),
    Mesh(Arc<Mesh>),
}

impl From<Affine> for Deform {
    fn from(map: Affine) -> Self {
        Self::Affine(map)
    }
}

impl From<Mesh> for Deform {
    fn from(mesh: Mesh) -> Self {
        Self::Mesh(Arc::new(mesh))
    }
}

impl Deform {
    /// The same change, for a plane whose origin is at (`dx`, `dy`) on the
    /// canvas. The result is on the canvas either way.
    pub fn shifted(&self, dx: i32, dy: i32) -> Self {
        match self {
            Self::Affine(map) => {
                Self::Affine(*map * Affine::translate((f64::from(dx), f64::from(dy))))
            }
            Self::Mesh(mesh) => Self::Mesh(Arc::new(mesh.shifted(dx, dy))),
        }
    }

    pub fn affine(&self) -> Option<Affine> {
        match self {
            Self::Affine(map) => Some(*map),
            Self::Mesh(_) => None,
        }
    }

    /// `src` covers `from`; the result is the new rectangle and its pixels.
    pub fn resample<const N: usize>(
        &self,
        src: &[[f32; N]],
        from: IRect,
        quality: Quality,
    ) -> (IRect, Vec<[f32; N]>) {
        match self {
            Self::Affine(map) => resample(src, from, *map, quality),
            Self::Mesh(mesh) => warp(src, from, mesh, quality),
        }
    }
}
