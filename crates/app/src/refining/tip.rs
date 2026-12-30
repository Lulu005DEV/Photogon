//! Drawing round brush strokes into a mask.

use photogon_core::IRect;

/// A round brush.
#[derive(Clone, Copy, Debug)]
pub struct Tip {
    pub radius: f32,
    /// The share of the radius that is fully covered.
    pub hardness: f32,
}

fn distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Draws the stroke into a mask `w` pixels wide, or rubs it out.
pub fn paint(mask: &mut [u8], w: usize, points: &[(f32, f32)], tip: Tip, taking: bool) {
    let h = mask.len() / w.max(1);
    let canvas = IRect::new(0, 0, w as i32, h as i32);
    let r = tip.radius.max(0.5);
    let solid = (r * tip.hardness.clamp(0.0, 1.0)).min(r - 0.5);
    let pairs = points.windows(2).map(|p| (p[0], p[1]));
    let dot = points.first().map(|&p| (p, p));
    for (a, b) in dot.into_iter().chain(pairs) {
        let area = IRect::from_corners(
            (a.0.min(b.0) - r - 1.0).floor() as i32,
            (a.1.min(b.1) - r - 1.0).floor() as i32,
            (a.0.max(b.0) + r + 1.0).ceil() as i32,
            (a.1.max(b.1) + r + 1.0).ceil() as i32,
        )
        .intersect(canvas);
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                let d = distance((x as f32 + 0.5, y as f32 + 0.5), a, b);
                let cover = ((r + 0.5 - d) / (r + 0.5 - solid)).clamp(0.0, 1.0);
                let cover = (cover * 255.0) as u8;
                let to = &mut mask[y as usize * w + x as usize];
                *to = if taking {
                    (*to).min(255 - cover)
                } else {
                    (*to).max(cover)
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stroke_covers_its_width_and_alt_takes_it_out_again() {
        let (w, h) = (640, 420);
        let mut mask = vec![0u8; w * h];
        let tip = Tip {
            radius: 20.0,
            hardness: 1.0,
        };
        let line = [(100.0, 200.0), (400.0, 200.0)];
        paint(&mut mask, w, &line, tip, false);
        assert_eq!(mask[200 * w + 250], 255);
        assert_eq!(mask[182 * w + 250], 255);
        assert_eq!(mask[176 * w + 250], 0);
        assert_eq!(mask[200 * w + 85], 255, "round ends");
        assert_eq!(mask[200 * w + 75], 0);
        paint(&mut mask, w, &line[..1], tip, true);
        assert_eq!(mask[200 * w + 100], 0);
        assert_eq!(mask[200 * w + 250], 255);
    }

    #[test]
    fn a_soft_brush_fades_towards_its_rim() {
        let (w, h) = (600, 400);
        let mut mask = vec![0u8; w * h];
        let tip = Tip {
            radius: 50.0,
            hardness: 0.0,
        };
        paint(&mut mask, w, &[(300.0, 200.0)], tip, false);
        let at = |x: usize| mask[200 * w + x];
        assert!(at(300) > 245);
        assert!((100..=150).contains(&at(325)), "{}", at(325));
        assert!(at(345) < 35);
    }
}
