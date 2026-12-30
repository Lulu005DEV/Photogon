//! Cropping with a turned box. The picture is turned the other way, so the
//! box ends up upright, and the new areas that appear (the corners of a
//! straightened picture, or a box dragged past the edge) can be filled.

use kurbo::{Affine, Point};

use super::crop::crop;
use super::crop_fill::fill_new_area;
use super::image::transform_all;
use super::resample::Quality;
use crate::doc::{Document, MAX_EDGE};
use crate::geom::IRect;
use crate::text::FontLibrary;
use crate::tile::Plane;

/// A crop box: where it is, how big it is and how far it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnedCrop {
    /// The middle of the box, in canvas pixels.
    pub centre: (f64, f64),
    /// Width and height of the result, in pixels.
    pub size: (i32, i32),
    /// Clockwise on screen, in radians.
    pub angle: f64,
}

impl TurnedCrop {
    /// Canvas to result: what is inside the box ends up upright, filling
    /// the new canvas.
    fn map(&self) -> Affine {
        Affine::translate((f64::from(self.size.0) / 2.0, f64::from(self.size.1) / 2.0))
            * Affine::rotate(-self.angle)
            * Affine::translate((-self.centre.0, -self.centre.1))
    }

    /// The pixels of the result that show nothing of a `canvas`-sized
    /// picture: 255 there, 0 where the picture is.
    pub fn new_area(&self, canvas: IRect) -> Plane<u8> {
        let back = self.map().inverse();
        let (w, h) = (f64::from(canvas.w), f64::from(canvas.h));
        let outside = |x: i32, y: i32| {
            let p = back * Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let inside = p.x > 0.0 && p.x < w && p.y > 0.0 && p.y < h;
            if inside { 0 } else { 255 }
        };
        let mut plane = Plane::new(0u8);
        for top in (0..self.size.1).step_by(256) {
            let rect = IRect::new(0, top, self.size.0, 256.min(self.size.1 - top));
            let data: Vec<u8> = (rect.y..rect.bottom())
                .flat_map(|y| (0..rect.w).map(move |x| (x, y)))
                .map(|(x, y)| outside(x, y))
                .collect();
            plane.write_rect(rect, &data);
        }
        plane
    }
}

/// Makes the box the new canvas. `delete_outside` drops what lay outside it;
/// `fill_new` fills the new areas the way Remove fills (basic).
pub fn crop_turned(
    doc: &mut Document,
    area: TurnedCrop,
    delete_outside: bool,
    fill_new: bool,
    fonts: &mut FontLibrary,
) -> bool {
    let limit = MAX_EDGE as i32;
    let (w, h) = area.size;
    if w < 1 || h < 1 || w > limit || h > limit {
        return false;
    }
    let hole = fill_new.then(|| area.new_area(doc.canvas()));
    transform_all(doc, area.map(), Quality::Automatic, fonts);
    // The layers now sit on the new canvas; the old size is still recorded.
    let rect = IRect::new(0, 0, w, h);
    if !crop(doc, rect, delete_outside) {
        // The box is as big as the canvas, so there was nothing to cut, but
        // turning pushed pixels past the edges.
        if delete_outside {
            super::crop::delete_outside(doc, rect);
        }
        (doc.width, doc.height) = (w as u32, h as u32);
        // The corners that came in are the Background's own color.
        doc.fill_background_gaps();
    }
    doc.extras.marks.clip(doc.canvas());
    if let Some(hole) = hole {
        let turned = area.angle.abs() > 1e-9;
        fill_new_area(doc, &hole, if turned { 2 } else { 0 });
    }
    true
}
