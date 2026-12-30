//! Feather and Density: what a mask lets through once its controls have
//! shaped it.

use crate::filter::blur;
use crate::geom::IRect;

/// The widest mask feather, in pixels.
pub const MAX_FEATHER: f32 = 250.0;

/// How far a feather reaches.
pub(crate) fn reach(feather: f32) -> i32 {
    (feather.clamp(0.0, MAX_FEATHER) * 3.0).ceil() as i32
}

/// Coverage over `rect` of a mask that `read` gives, blurred by `feather`.
/// With an `edge` (the canvas) the mask's outermost pixels go on beyond it,
/// so that the mask does not fade out along the canvas's edge.
pub(super) fn feathered(
    rect: IRect,
    feather: f32,
    edge: Option<IRect>,
    read: impl Fn(IRect) -> Vec<u8>,
) -> Vec<u8> {
    let feather = feather.clamp(0.0, MAX_FEATHER);
    if feather <= 0.0 || rect.is_empty() {
        return read(rect);
    }
    let reach = reach(feather);
    let wide = rect.inflate(reach);
    let within = edge.map_or(wide, |e| wide.intersect(e));
    let mut soft: Vec<f32> = if within == wide || within.is_empty() {
        read(wide).iter().map(|&v| f32::from(v)).collect()
    } else {
        let known = read(within);
        let mut out = Vec::with_capacity(wide.area());
        for y in wide.y..wide.bottom() {
            let y = y.clamp(within.y, within.bottom() - 1) - within.y;
            let row = &known[(y * within.w) as usize..][..within.w as usize];
            out.extend((wide.x..wide.right()).map(|x| {
                let x = x.clamp(within.x, within.right() - 1) - within.x;
                f32::from(row[x as usize])
            }));
        }
        out
    };
    blur::gaussian(&mut soft, wide.w as usize, wide.h as usize, feather);
    let mut out = Vec::with_capacity(rect.area());
    for y in 0..rect.h as usize {
        let row = (y + reach as usize) * wide.w as usize + reach as usize;
        let row = &soft[row..row + rect.w as usize];
        out.extend(row.iter().map(|v| (v + 0.5) as u8));
    }
    out
}

/// Lets what the mask hides show through again: all of it at density 0.
pub(super) fn thinned(data: &mut [u8], density: f32) {
    let density = density.clamp(0.0, 1.0);
    if density < 1.0 {
        for v in data {
            *v = (f32::from(*v) * density + 255.0 * (1.0 - density) + 0.5) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feathered_mask_does_not_fade_at_the_canvas_edge() {
        let canvas = IRect::new(0, 0, 40, 40);
        // White on the canvas, black beyond it.
        let read = |r: IRect| -> Vec<u8> {
            let at = |x, y| if canvas.contains(x, y) { 255 } else { 0 };
            (r.y..r.bottom())
                .flat_map(|y| (r.x..r.right()).map(move |x| at(x, y)))
                .collect()
        };
        let corner = IRect::new(0, 0, 1, 1);
        assert_eq!(feathered(corner, 8.0, Some(canvas), read)[0], 255);
        assert!(feathered(corner, 8.0, None, read)[0] < 100);
    }
}
