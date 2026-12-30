//! Frames: an outline that shows a picture, which is a smart object inside
//! it. The outline and the picture can be moved and resized on their own.

use std::sync::Arc;

use kurbo::Shape;
use serde::{Deserialize, Serialize};

use super::{Layer, LayerKind, PenPath, VectorMask};
use crate::geom::IRect;
use crate::tile::{Pixels, tiles_in};
use crate::transform::Deform;
use crate::vector::convert::{bez_of, pen_of};

/// What of a frame is moved or resized.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FramePart {
    #[default]
    Both,
    /// The outline; the picture stays.
    Frame,
    /// The picture; the outline stays.
    Content,
}

pub(super) type Inside = (Arc<Pixels>, (i32, i32));

/// The outline of a frame.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PicFrame {
    /// In the layer's own coordinates.
    pub outline: PenPath,
    /// The whole picture and how far it was moved since, kept while it or
    /// the outline is dragged.
    #[serde(skip)]
    pub(super) inside: Option<Inside>,
}

/// Equal when the outlines are.
impl PartialEq for PicFrame {
    fn eq(&self, other: &Self) -> bool {
        self.outline == other.outline
    }
}

impl PicFrame {
    pub fn of(outline: PenPath) -> Self {
        Self {
            outline,
            inside: None,
        }
    }

    fn from_bez(path: &kurbo::BezPath) -> Self {
        Self::of(pen_of("Frame", &crate::vector::convert::commands_of(path)))
    }

    pub fn rect(r: IRect) -> Self {
        let r = rect_of(r);
        Self::from_bez(&r.to_path(0.1))
    }

    pub fn ellipse(r: IRect) -> Self {
        Self::from_bez(&rect_of(r).to_ellipse().to_path(0.1))
    }

    /// The box round the outline, exactly.
    pub fn frame_box(&self) -> kurbo::Rect {
        let path = bez_of(&self.outline.commands());
        if path.elements().is_empty() {
            return kurbo::Rect::ZERO;
        }
        path.bounding_box()
    }

    /// The whole pixels the outline touches.
    pub fn bounds(&self) -> IRect {
        let b = self.frame_box();
        // Rounding noise must not add a row of pixels.
        let (x0, y0) = ((b.x0 + 1e-3).floor(), (b.y0 + 1e-3).floor());
        let (x1, y1) = ((b.x1 - 1e-3).ceil(), (b.y1 - 1e-3).ceil());
        IRect::new(x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32)
    }

    /// Takes the outline along with `map`.
    pub fn map(&mut self, map: &Deform) {
        match map {
            Deform::Affine(a) => self.outline.map(|p| {
                let q = *a * kurbo::Point::new(f64::from(p[0]), f64::from(p[1]));
                [q.x as f32, q.y as f32]
            }),
            Deform::Mesh(m) => self.outline.map(|p| {
                let q = m.carry([f64::from(p[0]), f64::from(p[1])]);
                [q[0] as f32, q[1] as f32]
            }),
        }
    }

    pub fn shift(&mut self, dx: i32, dy: i32) {
        let (dx, dy) = (dx as f32, dy as f32);
        self.outline.map(|p| [p[0] + dx, p[1] + dy]);
    }

    /// The part of a picture, moved by `(dx, dy)`, that the outline shows.
    pub(super) fn cut(&self, picture: &Pixels, (dx, dy): (i32, i32)) -> Pixels {
        let mut out = Pixels::new(picture.store());
        let area = self
            .bounds()
            .intersect(picture.alpha_bounds().translate(dx, dy));
        let mask = VectorMask {
            path: self.outline.clone(),
            ..VectorMask::default()
        };
        for tile in tiles_in(area) {
            let part = tile.rect().intersect(area);
            let much = mask.coverage(part);
            let mut data = picture.read_inks(part.translate(-dx, -dy));
            for (p, m) in data.iter_mut().zip(much) {
                p[3] *= f32::from(m) / 255.0;
                if m == 0 {
                    *p = [0.0; 5];
                }
            }
            out.write_inks(part, &data);
        }
        out.prune();
        out
    }
}

fn rect_of(r: IRect) -> kurbo::Rect {
    kurbo::Rect::new(
        f64::from(r.x),
        f64::from(r.y),
        f64::from(r.right()),
        f64::from(r.bottom()),
    )
}

impl Layer {
    pub fn frame(&self) -> Option<&PicFrame> {
        match &self.props.kind {
            LayerKind::Smart(s) => s.frame.as_deref(),
            _ => None,
        }
    }

    /// The box on the canvas the layer has for transforms and the like: that
    /// of its outline for a frame, otherwise of its pixels.
    pub fn own_box(&self) -> IRect {
        let (dx, dy) = self.props.offset;
        self.frame()
            .map_or_else(|| self.pixel_bounds(), |f| f.bounds().translate(dx, dy))
    }
}
