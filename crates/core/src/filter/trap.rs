//! Trapping: where two inks meet, the lighter one is printed a little way under
//! the darker one, so that no paper shows if the plates are not quite in line.

use rayon::prelude::*;

use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::paint::can_paint;
use crate::tile::InkPx;

/// How dark each ink prints when all of the paper is covered, for a neutral
/// eye: cyan, magenta, yellow and black, as printing handbooks have them.
const DENSITY: [f32; 4] = [0.61, 0.76, 0.16, 1.7];

/// Colors whose densities are nearer than this spread under each other, each
/// half as far. Cyan and magenta are.
const ALIKE: f32 = 0.2;

/// An ink spreads where there is this much more of it than next to it. The
/// soft changes of photographs stay as they are.
const STEP: f32 = 0.25;

pub const WIDEST: u32 = 10;

fn amounts(p: InkPx) -> [f32; 4] {
    [p[0], p[1], p[2], p[4]].map(|v| 1.0 - v)
}

fn density(ink: [f32; 4]) -> f32 {
    ink.iter().zip(DENSITY).map(|(v, d)| v * d).sum()
}

/// Spreads the inks of a layer by `width` pixels.
pub fn trap(doc: &mut Document, id: LayerId, width: u32) -> bool {
    let width = width.clamp(1, WIDEST) as i32;
    if doc.info.mode != ColorMode::Cmyk || !can_paint(doc, id) {
        return false;
    }
    let Some(layer) = doc.layer(id) else {
        return false;
    };
    let whole = layer.pixel_bounds();
    if whole.is_empty() {
        return false;
    }
    let around = offsets(width);
    let source = layer.clone();
    let band = (1 << 20) / whole.w.max(1) + 1;
    let mut top = whole.y;
    while top < whole.bottom() {
        let rows = band.min(whole.bottom() - top);
        let rect = IRect::new(whole.x, top, whole.w, rows);
        let done = spread(
            &source.read_whole(rect.inflate(width)),
            rect,
            width,
            &around,
        );
        if let Some(layer) = doc.layer_mut(id) {
            layer.write_whole(rect, &done);
        }
        top += rows;
    }
    true
}

/// Every place within reach, and whether it is within half of it.
fn offsets(width: i32) -> Vec<(i32, i32, bool)> {
    let far = |r: i32, x: i32, y: i32| x * x + y * y > r * r + r;
    let half = (width + 1) / 2;
    let side = -width..=width;
    side.clone()
        .flat_map(|y| side.clone().map(move |x| (x, y)))
        .filter(|&(x, y)| (x, y) != (0, 0) && !far(width, x, y))
        .map(|(x, y)| (x, y, !far(half, x, y)))
        .collect()
}

fn spread(px: &[InkPx], rect: IRect, width: i32, around: &[(i32, i32, bool)]) -> Vec<InkPx> {
    let wide = rect.w + 2 * width;
    let place = |x: i32, y: i32| ((y + width) * wide + x + width) as usize;
    let dark: Vec<f32> = px.par_iter().map(|p| density(amounts(*p))).collect();
    let one = |i: usize| {
        let (x, y) = (i as i32 % rect.w, i as i32 / rect.w);
        let at = place(x, y);
        let mut out = px[at];
        if out[3] <= 0.0 {
            return out;
        }
        let mine = amounts(px[at]);
        for &(dx, dy, near) in around {
            let other = place(x + dx, y + dy);
            // Nothing spreads out of clear parts, or into them.
            let apart = dark[at] - dark[other];
            if px[other][3] <= 0.0 || apart < -ALIKE || (apart < ALIKE && !near) {
                continue;
            }
            for (k, v) in amounts(px[other]).into_iter().enumerate() {
                if v - mine[k] > STEP {
                    let k = if k == 3 { 4 } else { k };
                    out[k] = out[k].min(1.0 - v);
                }
            }
        }
        out
    };
    (0..rect.area()).into_par_iter().map(one).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::mode::ModeRequest;

    /// Left half of one color, right half of another, as ink amounts.
    fn meeting(a: [f32; 4], b: [f32; 4]) -> (Document, LayerId) {
        let mut doc = Document::new(40, 12, Some([255; 4]));
        doc.convert_mode(&ModeRequest::Cmyk).unwrap();
        let id = doc.active.unwrap();
        let light = |[c, m, y, k]: [f32; 4]| [1.0 - c, 1.0 - m, 1.0 - y, 1.0, 1.0 - k];
        let px: Vec<_> = (0..480)
            .map(|i| if i % 40 < 20 { light(a) } else { light(b) })
            .collect();
        let all = doc.canvas();
        doc.layer_mut(id).unwrap().write_whole(all, &px);
        (doc, id)
    }

    fn row(doc: &Document, id: LayerId, ink: usize) -> Vec<bool> {
        let row = doc.layer(id).unwrap().read_whole(IRect::new(0, 6, 40, 1));
        row.iter().map(|p| p[ink] < 0.5).collect()
    }

    fn count(doc: &Document, id: LayerId, ink: usize) -> usize {
        row(doc, id, ink).into_iter().filter(|v| *v).count()
    }

    #[test]
    fn yellow_goes_under_cyan_and_not_the_other_way() {
        let (mut doc, id) = meeting([0.0, 0.0, 1.0, 0.0], [1.0, 0.0, 0.0, 0.0]);
        assert!(trap(&mut doc, id, 3));
        assert_eq!((count(&doc, id, 2), count(&doc, id, 0)), (23, 20));
    }

    #[test]
    fn cyan_and_magenta_share_and_everything_goes_under_black() {
        let (mut doc, id) = meeting([1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]);
        trap(&mut doc, id, 4);
        assert_eq!((count(&doc, id, 0), count(&doc, id, 1)), (22, 22));
        let (mut doc, id) = meeting([0.0, 1.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]);
        trap(&mut doc, id, 2);
        assert_eq!((count(&doc, id, 1), count(&doc, id, 2)), (22, 22));
        assert_eq!(count(&doc, id, 4), 20, "black stays where it is");
    }

    #[test]
    fn soft_changes_and_rgb_pictures_are_left_alone() {
        let (mut doc, id) = meeting([0.4, 0.1, 0.1, 0.0], [0.5, 0.2, 0.1, 0.0]);
        let before = doc.layer(id).unwrap().read_whole(doc.canvas());
        trap(&mut doc, id, 3);
        assert_eq!(doc.layer(id).unwrap().read_whole(doc.canvas()), before);
        let mut rgb = Document::new(8, 8, Some([255; 4]));
        let id = rgb.active.unwrap();
        assert!(!trap(&mut rgb, id, 3));
    }
}
