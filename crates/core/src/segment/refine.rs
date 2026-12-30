//! Select and Mask: makes a rough mask follow the real edges of the picture
//! with a guided filter, then smooths, sharpens, moves and feathers it. This
//! is classical matting. It has no idea what hair is, so fine strands that
//! the guide image does not separate are lost.

use super::guided::guided_filter;
use super::image::Image;
use crate::filter::blur::gaussian;
use crate::filter::distance::distance_to;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Refine {
    /// Width in pixels of the band round the edge that is re-fitted to the image.
    pub radius: f32,
    /// Rounds jagged edges (0..=20 pixels).
    pub smooth: f32,
    /// Blurs the edge by this many pixels.
    pub feather: f32,
    /// Hardens the edge (0..=1).
    pub contrast: f32,
    /// Moves the edge: positive grows the mask, negative shrinks it (-100..=100).
    pub shift: f32,
}

pub fn refine(image: &Image, mask: &[u8], settings: Refine) -> Vec<u8> {
    let (w, h) = (image.w, image.h);
    let mut m: Vec<f32> = mask.iter().map(|&v| f32::from(v) / 255.0).collect();
    if settings.radius > 0.0 {
        let inside: Vec<bool> = m.iter().map(|&v| v >= 0.5).collect();
        let to_in = distance_to(&inside, w, h);
        let outside: Vec<bool> = inside.iter().map(|&v| !v).collect();
        let to_out = distance_to(&outside, w, h);
        let fitted = guided_filter(image, &m, (settings.radius.ceil() as usize).max(1), 1e-3);
        for i in 0..w * h {
            let d = if inside[i] { to_out[i] } else { to_in[i] };
            if d <= settings.radius {
                m[i] = fitted[i];
            }
        }
    }
    finish(m, w, h, settings)
}

/// Smooth, Contrast, Shift Edge and Feather, in that order.
pub(super) fn finish(mut m: Vec<f32>, w: usize, h: usize, settings: Refine) -> Vec<u8> {
    if settings.smooth > 0.0 {
        gaussian(&mut m, w, h, settings.smooth * 0.5);
        m.iter_mut()
            .for_each(|v| *v = ((*v - 0.5) * 3.0 + 0.5).clamp(0.0, 1.0));
    }
    let k = 1.0 + settings.contrast.clamp(0.0, 1.0) * 8.0;
    let moved = settings.shift.clamp(-100.0, 100.0) / 200.0;
    m.iter_mut()
        .for_each(|v| *v = (((*v + moved).clamp(0.0, 1.0) - 0.5) * k + 0.5).clamp(0.0, 1.0));
    gaussian(&mut m, w, h, settings.feather);
    m.iter().map(|&v| (v * 255.0 + 0.5) as u8).collect()
}
