//! How much of a mask is at a place of the picture.

use super::area::Field;
use super::masks::{Mask, Place, Shape, Stroke};
use super::space::{decode, oklab, smooth};
use crate::doc::CombineOp;

/// The longer side of the plane that brush strokes are drawn on.
const LONG: f32 = 1536.0;

enum Ready {
    Drawn(Field),
    Linear(Place, Place),
    Radial(Place, [f32; 2], f32, f32),
    Color(Vec<[f32; 3]>, f32),
    Luminance([f32; 4]),
}

pub struct Weigher {
    parts: Vec<(CombineOp, bool, Ready)>,
    invert: bool,
    /// Width and height as parts of the longer side.
    shape: (f32, f32),
}

/// Distance from a point to a line of points, all in pixels.
pub fn away(p: (f32, f32), line: &[(f32, f32)]) -> f32 {
    if let [only] = line {
        return (p.0 - only.0).hypot(p.1 - only.1);
    }
    line.windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = (dx * dx + dy * dy).max(1e-9);
            let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / long).clamp(0.0, 1.0);
            (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
        })
        .fold(f32::MAX, f32::min)
}

/// 1 well inside, 0 outside, for a brush of radius `r`.
pub fn soft(d: f32, r: f32, feather: f32) -> f32 {
    let hard = r * (1.0 - feather.clamp(0.0, 1.0) * 0.95);
    1.0 - smooth(hard.min(r - 0.7), r + 0.3, d)
}

fn draw(strokes: &[Stroke], shape: (f32, f32)) -> Field {
    let (w, h) = (
        (shape.0 * LONG).round().max(1.0) as usize,
        (shape.1 * LONG).round().max(1.0) as usize,
    );
    let mut plane = Field::new(w, h, vec![0.0; w * h]);
    for s in strokes.iter().filter(|s| !s.points.is_empty()) {
        let line: Vec<(f32, f32)> = s
            .points
            .iter()
            .map(|p| (p[0] * w as f32, p[1] * h as f32))
            .collect();
        let r = (s.size * LONG).max(1.0);
        // Long strokes go piece by piece, so that only the places near each
        // piece are looked at.
        let mut own = vec![0.0f32; w * h];
        let pieces: Vec<&[(f32, f32)]> = if line.len() == 1 {
            vec![&line[..]]
        } else {
            line.windows(2).collect()
        };
        for piece in pieces {
            let edge = |f: fn(f32, f32) -> f32, k: fn(&(f32, f32)) -> f32| {
                piece.iter().map(k).reduce(f).unwrap_or(0.0)
            };
            let x0 = (edge(f32::min, |p| p.0) - r - 1.0).max(0.0) as usize;
            let y0 = (edge(f32::min, |p| p.1) - r - 1.0).max(0.0) as usize;
            let x1 = ((edge(f32::max, |p| p.0) + r + 2.0).max(0.0) as usize).min(w);
            let y1 = ((edge(f32::max, |p| p.1) + r + 2.0).max(0.0) as usize).min(h);
            for y in y0..y1 {
                for x in x0..x1 {
                    let d = away((x as f32 + 0.5, y as f32 + 0.5), piece);
                    let v = &mut own[y * w + x];
                    *v = v.max(soft(d, r, s.feather));
                }
            }
        }
        for (v, o) in plane.v.iter_mut().zip(own) {
            *v = if s.erase {
                *v * (1.0 - o * s.flow)
            } else {
                *v + (1.0 - *v) * o * s.flow
            };
        }
    }
    plane
}

impl Weigher {
    pub fn new(mask: &Mask, size: (usize, usize)) -> Self {
        let long = size.0.max(size.1) as f32;
        let shape = (size.0 as f32 / long, size.1 as f32 / long);
        let ready = |s: &Shape| match s {
            Shape::Brush(strokes) => Ready::Drawn(draw(strokes, shape)),
            Shape::Linear { from, to } => Ready::Linear(*from, *to),
            Shape::Radial {
                center,
                radii,
                angle,
                feather,
            } => Ready::Radial(*center, *radii, angle.to_radians(), feather / 100.0),
            Shape::Color { picked, range } => {
                let labs = picked.iter().map(|c| oklab(c.map(decode))).collect();
                Ready::Color(labs, 0.02 + 0.16 * range / 100.0)
            }
            Shape::Luminance(r) => Ready::Luminance(*r),
            Shape::Found(f) => Ready::Drawn(f.field()),
        };
        let parts = mask.parts.iter();
        Self {
            parts: parts.map(|p| (p.op, p.invert, ready(&p.shape))).collect(),
            invert: mask.invert,
            shape,
        }
    }

    /// `srgb` is the picture's own color there, before any slider.
    pub fn at(&self, p: Place, srgb: [f32; 3]) -> f32 {
        let mut all = 0.0f32;
        for (i, (op, invert, part)) in self.parts.iter().enumerate() {
            let v = self.part(part, p, srgb);
            let v = if *invert { 1.0 - v } else { v };
            all = match op {
                CombineOp::Subtract => all * (1.0 - v),
                CombineOp::Intersect if i > 0 => all * v,
                _ => all + (1.0 - all) * v,
            };
        }
        if self.invert { 1.0 - all } else { all }
    }

    fn part(&self, part: &Ready, p: Place, srgb: [f32; 3]) -> f32 {
        let (w, h) = self.shape;
        match part {
            Ready::Drawn(f) => f.at(p[0], p[1]),
            Ready::Linear(a, b) => {
                let (dx, dy) = ((b[0] - a[0]) * w, (b[1] - a[1]) * h);
                let long = (dx * dx + dy * dy).max(1e-9);
                let t = ((p[0] - a[0]) * w * dx + (p[1] - a[1]) * h * dy) / long;
                1.0 - smooth(0.0, 1.0, t)
            }
            Ready::Radial(c, r, angle, feather) => {
                let (dx, dy) = ((p[0] - c[0]) * w, (p[1] - c[1]) * h);
                let (sin, cos) = angle.sin_cos();
                let x = (dx * cos + dy * sin) / r[0].max(1e-4);
                let y = (dy * cos - dx * sin) / r[1].max(1e-4);
                1.0 - smooth((1.0 - feather).min(0.995), 1.0, x.hypot(y))
            }
            Ready::Color(labs, reach) => {
                let [l, a, b] = oklab(srgb.map(decode));
                let far = labs
                    .iter()
                    .map(|q| ((l - q[0]) * 0.45).hypot((a - q[1]).hypot(b - q[2])))
                    .fold(f32::MAX, f32::min);
                1.0 - smooth(reach * 0.5, reach * 1.2, far)
            }
            Ready::Luminance([a, b, c, d]) => {
                let y = 0.2126 * srgb[0] + 0.7152 * srgb[1] + 0.0722 * srgb[2];
                let up = if b > a {
                    smooth(*a, *b, y)
                } else {
                    f32::from(y >= *a)
                };
                let down = if d > c {
                    1.0 - smooth(*c, *d, y)
                } else {
                    f32::from(y <= *c)
                };
                up * down
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::develop::masks::MaskPart;

    #[test]
    fn parts_add_take_away_and_meet() {
        let left = Shape::Linear {
            from: [0.4, 0.5],
            to: [0.6, 0.5],
        };
        let round = Shape::Radial {
            center: [0.2, 0.5],
            radii: [0.1, 0.1],
            angle: 0.0,
            feather: 0.0,
        };
        let mut m = Mask::new("Mask 1".into(), left);
        let see = |m: &Mask, x: f32| Weigher::new(m, (200, 100)).at([x, 0.5], [0.5; 3]);
        assert!(see(&m, 0.1) > 0.99 && see(&m, 0.9) < 0.01);
        assert!((see(&m, 0.5) - 0.5).abs() < 0.02);
        m.parts.push(MaskPart {
            op: CombineOp::Subtract,
            invert: false,
            shape: round,
        });
        assert!(see(&m, 0.2) < 0.01 && see(&m, 0.35) > 0.99);
        m.parts[1].op = CombineOp::Intersect;
        assert!(see(&m, 0.2) > 0.99 && see(&m, 0.35) < 0.01);
        m.invert = true;
        assert!(see(&m, 0.2) < 0.01);
    }

    #[test]
    fn a_stroke_is_where_it_was_drawn() {
        let stroke = Stroke {
            points: vec![[0.2, 0.5], [0.8, 0.5]],
            size: 0.05,
            feather: 0.0,
            flow: 1.0,
            erase: false,
        };
        let m = Mask::new("Mask 1".into(), Shape::Brush(vec![stroke]));
        let w = Weigher::new(&m, (400, 200));
        assert!(w.at([0.5, 0.5], [0.0; 3]) > 0.99);
        assert!(w.at([0.5, 0.58], [0.0; 3]) > 0.99 && w.at([0.5, 0.65], [0.0; 3]) < 0.01);
    }
}
