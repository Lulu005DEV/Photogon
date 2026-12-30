//! Sky Replacement (basic). Select Sky finds the sky; a new layer holding the
//! chosen sky goes on top, hidden everywhere except where the sky was. The
//! foreground is not relit, there is no haze matching and the edge is only as
//! good as Select Sky's.

use rayon::prelude::*;

use super::image::Image;
use super::sky::find_sky;
use super::sky_edge::{fill_by_colour, move_edge, soften};
use super::sky_leaves::between_leaves;
use crate::doc::{Document, Layer, LayerId, LayerKind, set_mask};
use crate::tile::Pixels;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkySettings {
    /// Pixels the sky edge moves into the ground (positive) or the sky (negative).
    pub shift_edge: f32,
    /// Pixels of softening along the edge.
    pub fade: f32,
    /// Stops of exposure, -2 to 2.
    pub brightness: f32,
    /// How large the new sky is drawn: 1 fits the picture, 2 is twice that.
    pub scale: f32,
    /// Where the part of a larger sky that shows is taken from, 0 to 1.
    pub pan: (f32, f32),
    pub flip: bool,
}

impl Default for SkySettings {
    fn default() -> Self {
        Self {
            shift_edge: 1.0,
            fade: 2.0,
            brightness: 0.0,
            scale: 1.0,
            pan: (0.5, 0.0),
            flip: false,
        }
    }
}

fn sample(sky: &Image, x: f32, y: f32) -> [f32; 3] {
    let (x, y) = (
        x.clamp(0.0, sky.w as f32 - 1.0),
        y.clamp(0.0, sky.h as f32 - 1.0),
    );
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(sky.w - 1), (y0 + 1).min(sky.h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let mix = |a: [f32; 3], b: [f32; 3], f: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * f);
    let top = mix(sky.at(x0, y0), sky.at(x1, y0), fx);
    mix(top, mix(sky.at(x0, y1), sky.at(x1, y1), fx), fy)
}

/// The sky covering a `w` × `h` canvas, as straight RGB.
fn cover(sky: &Image, w: usize, h: usize, s: &SkySettings) -> Vec<[f32; 3]> {
    let k = (w as f32 / sky.w as f32).max(h as f32 / sky.h as f32) * s.scale.max(1.0);
    let (extra_x, extra_y) = (sky.w as f32 - w as f32 / k, sky.h as f32 - h as f32 / k);
    let gain = s.brightness.clamp(-2.0, 2.0).exp2();
    let place = |i: usize| {
        let (x, y) = (i % w, i / w);
        let u = (x as f32 + 0.5) / k + extra_x * s.pan.0;
        let u = if s.flip { sky.w as f32 - u } else { u };
        let v = (y as f32 + 0.5) / k + extra_y * s.pan.1;
        sample(sky, u - 0.5, v - 0.5).map(|c| (c * gain).clamp(0.0, 1.0))
    };
    (0..w * h).into_par_iter().map(place).collect()
}

/// Puts `sky` over the sky found in the picture, as a new layer with a mask.
/// `None` if no sky was found.
pub fn replace_sky(doc: &mut Document, sky: &Image, s: &SkySettings) -> Option<LayerId> {
    let picture = Image::from_doc(doc, doc.canvas());
    let mut found = find_sky(&picture)?;
    refine_sky(&mut found, &picture);
    replace_found_sky(doc, sky, s, &found)
}

/// Adds what the search for the sky leaves out: the rim along objects and the
/// gaps between leaves and twigs.
pub fn refine_sky(found: &mut [f32], picture: &Image) {
    fill_by_colour(found, picture);
    between_leaves(found, picture);
}

/// The same where the sky was already found and refined: one number from 0
/// to 1 for each pixel.
pub fn replace_found_sky(
    doc: &mut Document,
    sky: &Image,
    s: &SkySettings,
    found: &[f32],
) -> Option<LayerId> {
    if sky.w == 0 || sky.h == 0 {
        return None;
    }
    let canvas = doc.canvas();
    let (w, h) = (canvas.w as usize, canvas.h as usize);
    let mut mask = found.to_vec();
    if s.shift_edge != 0.0 {
        mask = move_edge(&mask, w, h, s.shift_edge);
    }
    soften(&mut mask, w, h, s.fade);
    let data: Vec<[f32; 4]> = cover(sky, w, h, s)
        .into_iter()
        .map(|c| [c[0], c[1], c[2], 1.0])
        .collect();
    let pixels = doc.adopt(Pixels::from_rect(doc.depth, canvas, &data));
    let id = doc.allocate_id();
    let mut layer = Layer::new(id, "Sky", LayerKind::Raster);
    layer.pixels = pixels;
    doc.insert_top(layer);
    let bytes: Vec<u8> = mask.iter().map(|&m| (m * 255.0).round() as u8).collect();
    set_mask(doc, id, canvas, &bytes).then_some(id)
}
