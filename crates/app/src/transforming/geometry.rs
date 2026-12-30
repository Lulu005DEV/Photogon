//! Where the box is: the numbers behind the handles.

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use photogon_core::transform::Lattice;

use super::{Mode, Session};

/// The transform relative to the box as Free found it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Where the centre of the box now is.
    pub center: Pos2,
    pub scale: Vec2,
    /// Radians, clockwise on screen.
    pub angle: f32,
    /// Leaning across and down, in radians.
    pub skew: Vec2,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            center: Pos2::ZERO,
            scale: vec2(1.0, 1.0),
            angle: 0.0,
            skew: Vec2::ZERO,
        }
    }
}

/// The furthest the box leans: past this it would be a line.
pub const MOST_SKEW: f32 = 85.0;

impl Params {
    /// The numbers that `map` stands for, about the point `middle`.
    pub fn of(map: kurbo::Affine, middle: Pos2) -> Self {
        let [a, b, c, d, ..] = map.as_coeffs();
        let across = a.hypot(b).max(1e-9);
        let down = (a * d - b * c) / across;
        let angle = b.atan2(a);
        let lean = (angle.cos() * c + angle.sin() * d) / down;
        let q = map * kurbo::Point::new(f64::from(middle.x), f64::from(middle.y));
        // Rounding noise would show up as "100.0001%".
        let tidy = |v: f64| if (v - v.round()).abs() < 1e-6 { v.round() } else { v } as f32;
        Self {
            center: pos2(q.x as f32, q.y as f32),
            scale: vec2(tidy(across), tidy(down)),
            angle: tidy(angle),
            skew: vec2(tidy(lean.atan()), 0.0),
        }
    }

    /// Leaning, then turning: what happens after scaling, as rows.
    fn lean_and_turn(&self) -> [Vec2; 2] {
        let (sin, cos) = self.angle.sin_cos();
        let (across, down) = (self.skew.x.tan(), self.skew.y.tan());
        [
            vec2(cos - sin * down, cos * across - sin),
            vec2(sin + cos * down, sin * across + cos),
        ]
    }

    /// Leans and turns a step from the middle of the box.
    pub fn lean(&self, v: Vec2) -> Vec2 {
        let [a, b] = self.lean_and_turn();
        vec2(a.dot(v), b.dot(v))
    }

    /// The step that [`Self::lean`] made into `v`.
    pub fn unlean(&self, v: Vec2) -> Vec2 {
        let [a, b] = self.lean_and_turn();
        let det = a.x * b.y - a.y * b.x;
        let det = if det.abs() < 1e-3 {
            1e-3f32.copysign(det)
        } else {
            det
        };
        vec2(b.y * v.x - a.y * v.y, a.x * v.y - b.x * v.x) / det
    }
}

/// What the box held when Free began: the picture as it was, or what Skew,
/// Distort, Perspective or Warp had made of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Base {
    #[default]
    Plain,
    Corners([Pos2; 4]),
    Surface(Box<Lattice>),
}

fn as_pos(p: [f64; 2]) -> Pos2 {
    pos2(p[0] as f32, p[1] as f32)
}

/// The upright box around a warped surface.
fn around(grid: &Lattice) -> Rect {
    const STEPS: usize = 12;
    let at = |k: usize| k as f64 / STEPS as f64;
    let mut r = Rect::NOTHING;
    for j in 0..=STEPS {
        for i in 0..=STEPS {
            r.extend_with(as_pos(grid.at(at(i), at(j))));
        }
    }
    r
}

impl Session {
    /// The upright box that Free moves, scales and turns.
    pub fn frame(&self) -> Rect {
        let b = self.bounds;
        match &self.base {
            Base::Plain => {
                Rect::from_min_size(pos2(b.x as f32, b.y as f32), vec2(b.w as f32, b.h as f32))
            }
            Base::Corners(q) => Rect::from_points(q),
            Base::Surface(grid) => around(grid),
        }
    }

    pub fn size(&self) -> Vec2 {
        self.frame().size()
    }

    pub(super) fn origin_center(&self) -> Pos2 {
        self.frame().center()
    }

    /// Position of a point of the box, given in -1..1 on each axis.
    pub fn point(&self, hx: f32, hy: f32) -> Pos2 {
        self.point_of(self.params, vec2(hx, hy))
    }

    pub(super) fn point_of(&self, at: Params, spot: Vec2) -> Pos2 {
        at.center + at.lean(self.size() / 2.0 * spot * at.scale)
    }

    /// Where the reference point was when the box looked like `at`.
    pub(super) fn pivot_point_of(&self, at: Params) -> Pos2 {
        self.point_of(at, self.pivot)
    }

    /// The reference point, where it now is.
    pub fn pivot_point(&self) -> Pos2 {
        self.pivot_point_of(self.params)
    }

    /// `next` moved so that the reference point stays at `spot`.
    pub(super) fn pinned(&self, next: Params, spot: Pos2) -> Params {
        let off = next.lean(self.size() / 2.0 * self.pivot * next.scale);
        Params {
            center: spot - off,
            ..next
        }
    }

    /// The map from the box as Free found it to where it is now.
    pub fn map(&self) -> kurbo::Affine {
        let p = self.params;
        let from = self.origin_center();
        let [a, b] = p.lean_and_turn().map(|r| (f64::from(r.x), f64::from(r.y)));
        kurbo::Affine::translate((f64::from(p.center.x), f64::from(p.center.y)))
            * kurbo::Affine::new([a.0, b.0, a.1, b.1, 0.0, 0.0])
            * kurbo::Affine::scale_non_uniform(f64::from(p.scale.x), f64::from(p.scale.y))
            * kurbo::Affine::translate((-f64::from(from.x), -f64::from(from.y)))
    }

    /// Where Free has taken a point of its base.
    fn carried(&self, p: Pos2) -> Pos2 {
        let q = self.map() * kurbo::Point::new(f64::from(p.x), f64::from(p.y));
        pos2(q.x as f32, q.y as f32)
    }

    pub(super) fn free_unchanged(&self) -> bool {
        self.params == self.first && (self.base == Base::Plain || !self.touched)
    }

    /// The four corners of the picture, top left first and clockwise, as
    /// they are now.
    pub fn corners(&self) -> [Pos2; 4] {
        match (self.mode, &self.base) {
            (Mode::Free, Base::Corners(q)) => q.map(|p| self.carried(p)),
            (Mode::Free, _) => {
                [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| self.point(x, y))
            }
            _ => self.quad,
        }
    }
}
