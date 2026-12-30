//! Changing how the box is changed, and the turns and mirrors that work the
//! same in every mode.

use egui::{Pos2, Vec2, pos2, vec2};
use photogon_core::transform::Lattice;

use super::{Base, Mode, Params, Session};

/// Turns and mirrors about the reference point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Half,
    Clockwise,
    CounterClockwise,
    FlipHorizontal,
    FlipVertical,
}

impl Turn {
    /// What it does to a step from the reference point.
    fn of(self, v: Vec2) -> Vec2 {
        match self {
            Self::Half => -v,
            Self::Clockwise => vec2(-v.y, v.x),
            Self::CounterClockwise => vec2(v.y, -v.x),
            Self::FlipHorizontal => vec2(-v.x, v.y),
            Self::FlipVertical => vec2(v.x, -v.y),
        }
    }

    /// The same, as numbers in the bar.
    fn numbers(self, p: Params) -> Params {
        use std::f32::consts::{FRAC_PI_2, PI, TAU};
        let turned = |by: f32| {
            let mut angle = (p.angle + by).rem_euclid(TAU);
            if angle > PI + 1e-4 {
                angle -= TAU;
            }
            Params { angle, ..p }
        };
        let mirrored = |scale: Vec2| Params {
            angle: -p.angle,
            skew: -p.skew,
            scale: p.scale * scale,
            ..p
        };
        match self {
            Self::Half => turned(PI),
            Self::Clockwise => turned(FRAC_PI_2),
            Self::CounterClockwise => turned(-FRAC_PI_2),
            Self::FlipHorizontal => mirrored(vec2(-1.0, 1.0)),
            Self::FlipVertical => mirrored(vec2(1.0, -1.0)),
        }
    }
}

impl Session {
    /// Turns or mirrors the box. False where the mode has no box to turn.
    pub fn turn(&mut self, how: Turn) -> bool {
        match self.mode {
            Mode::Free => {
                let spot = self.pivot_point();
                let next = how.numbers(self.params);
                self.params = self.pinned(next, spot);
            }
            Mode::Skew | Mode::Distort | Mode::Perspective => {
                let mid = middle(self.quad);
                self.quad = self.quad.map(|p| mid + how.of(p - mid));
                self.touched = true;
            }
            Mode::Warp => {
                let ends = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
                let mid = middle(ends.map(|(u, v)| as_pos(self.grid.at(u, v))));
                for p in &mut self.grid.points {
                    let q = mid + how.of(as_pos(*p) - mid);
                    *p = [f64::from(q.x), f64::from(q.y)];
                }
                self.shape = None;
                self.touched = true;
            }
            Mode::Puppet | Mode::PerspectiveWarp => return false,
        }
        true
    }

    /// Back to the box as it was when the transform began.
    fn start_again(&mut self) {
        self.base = Base::Plain;
        if self.own.take().is_some() {
            // These modes bend the layer as it lies on the canvas.
            self.bounds = self.area;
        }
        self.params = Params {
            center: self.origin_center(),
            ..Params::default()
        };
        self.first = self.params;
        self.grid = Lattice::even(self.bounds);
        (self.shape, self.cut) = (None, None);
        self.pins.clear();
        self.pin = None;
        self.touched = false;
        self.laying_out = true;
        self.quad = self.corners_of_box();
        self.facets = super::planes::first(inset(self.quad));
    }

    fn corners_of_box(&self) -> [Pos2; 4] {
        let b = self.bounds;
        let (x, y) = (b.x as f32, b.y as f32);
        let (r, d) = (b.right() as f32, b.bottom() as f32);
        [pos2(x, y), pos2(r, y), pos2(r, d), pos2(x, d)]
    }

    /// Switches how the box is changed. What was done so far goes with it
    /// where the new mode can show it: between Free, Skew, Distort and
    /// Perspective, from those to Warp, and from Warp back to Free.
    /// Otherwise the box starts again from the original.
    pub fn change_mode(&mut self, to: Mode) {
        let from = self.mode;
        if from == to {
            return;
        }
        let boxed = |m: Mode| m == Mode::Free || m.bends_corners();
        let warped = matches!(self.base, Base::Surface(_)) && from == Mode::Free;
        let corners = self.corners();
        let moved = !self.unchanged();
        match (from, to) {
            (Mode::Warp, Mode::Free) if moved => {
                self.free_from(Base::Surface(Box::new(self.grid.clone())));
            }
            (a, Mode::Free) if a.bends_corners() && moved => {
                self.free_from(Base::Corners(corners));
            }
            (Mode::Free, Mode::Warp) if warped => {
                if let Base::Surface(grid) = &self.base {
                    self.grid = grid.moved(self.map());
                }
                self.touched = moved;
            }
            (a, Mode::Warp) if boxed(a) => {
                self.grid = Lattice::fit(|u, v| between(corners, u, v), 1, 1);
                self.quad = corners;
                self.touched = moved;
            }
            (a, b) if boxed(a) && boxed(b) && !warped => {
                self.quad = corners;
                self.touched = moved;
            }
            _ => self.start_again(),
        }
        if to == Mode::PerspectiveWarp {
            self.quad = self.corners_of_box();
            self.facets = super::planes::first(inset(self.quad));
            self.laying_out = true;
        }
        self.mode = to;
        self.only = super::Only::default();
        self.drag = None;
    }

    fn free_from(&mut self, base: Base) {
        self.base = base;
        self.touched = true;
        self.params = Params {
            center: self.origin_center(),
            ..Params::default()
        };
    }
}

fn as_pos(p: [f64; 2]) -> Pos2 {
    pos2(p[0] as f32, p[1] as f32)
}

fn middle(q: [Pos2; 4]) -> Pos2 {
    (q.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2()) / 4.0).to_pos2()
}

/// A plane marked on the picture to start with: the middle of the box.
fn inset(q: [Pos2; 4]) -> [Pos2; 4] {
    let mid = middle(q);
    q.map(|p| mid + (p - mid) * 0.6)
}

/// The place (`u`, `v`) of the box with these corners.
fn between(q: [Pos2; 4], u: f64, v: f64) -> [f64; 2] {
    let top = q[0].lerp(q[1], u as f32);
    let bottom = q[3].lerp(q[2], u as f32);
    let p = top.lerp(bottom, v as f32);
    [f64::from(p.x), f64::from(p.y)]
}
