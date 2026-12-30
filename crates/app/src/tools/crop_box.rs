//! The crop box: its place, its turn and how dragging changes it.

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use photogon_core::IRect;

use super::crop_view_move::Held;

/// Which part of the box is being dragged: edges as -1, 0 or 1 per axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    Move,
    /// The picture moves under the box.
    Slide(Held),
    Edge(i8, i8),
    /// Turning the box about its middle.
    Turn,
    /// Drawing a line that should end up level.
    Level,
}

#[derive(Clone, Copy, Debug)]
pub struct CropBox {
    /// The box as if it were not turned, in canvas pixels.
    pub rect: Rect,
    /// Clockwise on screen, in radians, about the middle of `rect`.
    pub angle: f32,
    pub(super) grip: Grip,
    pub(super) start: Rect,
    pub(super) start_angle: f32,
    /// Turning: the direction of the pointer from the middle, on screen,
    /// when the drag began.
    pub(super) turn_from: f32,
    /// False for the box Crop starts with, until the user has used it.
    pub(super) touched: bool,
    /// The next drag draws a line to be made level.
    pub straighten: bool,
    /// The line being drawn.
    pub line: Option<(Pos2, Pos2)>,
}

fn turn(v: Vec2, angle: f32) -> Vec2 {
    let (sin, cos) = angle.sin_cos();
    vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
}

impl CropBox {
    pub(super) fn new(rect: Rect, grip: Grip, touched: bool) -> Self {
        Self {
            rect,
            angle: 0.0,
            grip,
            start: rect,
            start_angle: 0.0,
            turn_from: 0.0,
            touched,
            straighten: false,
            line: None,
        }
    }

    /// A box around the whole canvas, which is where Crop starts.
    pub fn full(width: u32, height: u32) -> Self {
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(width as f32, height as f32));
        Self::new(rect, Grip::Move, false)
    }

    /// The box snapped to whole pixels, ignoring any turn.
    pub fn pixels(&self) -> IRect {
        let r = self.rect;
        IRect::from_corners(
            r.left().round() as i32,
            r.top().round() as i32,
            r.right().round() as i32,
            r.bottom().round() as i32,
        )
    }

    pub fn is_turned(&self) -> bool {
        self.angle.abs() > 1e-4
    }

    /// An edge or a corner is being dragged.
    pub fn is_resizing(&self) -> bool {
        matches!(self.grip, Grip::Edge(..))
    }

    /// The box is being turned.
    pub fn is_turning(&self) -> bool {
        self.grip == Grip::Turn
    }

    /// A point of the picture, in the box's own upright frame.
    pub fn to_local(&self, p: Pos2) -> Pos2 {
        let c = self.rect.center();
        c + turn(p - c, -self.angle)
    }

    /// The four corners as they are drawn: top left, top right, bottom
    /// right, bottom left.
    pub fn corners(&self) -> [Pos2; 4] {
        let c = self.rect.center();
        [
            self.rect.left_top(),
            self.rect.right_top(),
            self.rect.right_bottom(),
            self.rect.left_bottom(),
        ]
        .map(|p| c + turn(p - c, self.angle))
    }

    /// Where the grips are, for drawing handles: corners, then edge middles.
    pub fn handles(&self) -> [Pos2; 8] {
        let (c, r) = (self.rect.center(), self.rect);
        let spots = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
            pos2(c.x, r.top()),
            pos2(r.right(), c.y),
            pos2(c.x, r.bottom()),
            pos2(r.left(), c.y),
        ];
        spots.map(|p| c + turn(p - c, self.angle))
    }

    /// Fits the largest box of width:height `ratio` inside this one, about
    /// the same middle.
    pub fn fit_ratio(&mut self, ratio: f32) {
        let (c, w, h) = (self.rect.center(), self.rect.width(), self.rect.height());
        let (nw, nh) = if w / h.max(1e-3) > ratio {
            (h * ratio, h)
        } else {
            (w, w / ratio)
        };
        self.rect = Rect::from_center_size(c, vec2(nw, nh));
        self.touched = true;
    }

    /// Where `rect` would be if its own point `spot` sat at the place the
    /// same point of `before` had.
    fn keep_still(
        before: Rect,
        spot_before: Pos2,
        mut now: Rect,
        spot_now: Pos2,
        angle: f32,
    ) -> Rect {
        let place = |r: Rect, p: Pos2| r.center() + turn(p - r.center(), angle);
        now = now.translate(place(before, spot_before) - place(now, spot_now));
        now
    }

    /// Drags edge or corner `(x, y)` by `delta` (canvas pixels) with the
    /// opposite edge or corner staying where it is on the screen.
    pub(super) fn resize(&mut self, x: i8, y: i8, delta: Vec2, ratio: Option<f32>) {
        let (start, d) = (self.start, turn(delta, -self.angle));
        let mut r = start;
        match x.cmp(&0) {
            std::cmp::Ordering::Less => r.min.x += d.x,
            std::cmp::Ordering::Greater => r.max.x += d.x,
            std::cmp::Ordering::Equal => {}
        }
        match y.cmp(&0) {
            std::cmp::Ordering::Less => r.min.y += d.y,
            std::cmp::Ordering::Greater => r.max.y += d.y,
            std::cmp::Ordering::Equal => {}
        }
        r = Rect::from_two_pos(r.min, r.max);
        if let Some(k) = ratio {
            r = ratio_fit(r, start, (x, y), k);
        }
        let far = |r: Rect| {
            let c = r.center();
            let pick = |g: i8, low: f32, high: f32, mid: f32| match g {
                g if g < 0 => high,
                g if g > 0 => low,
                _ => mid,
            };
            pos2(
                pick(x, r.left(), r.right(), c.x),
                pick(y, r.top(), r.bottom(), c.y),
            )
        };
        self.rect = Self::keep_still(start, far(start), r, far(r), self.angle);
    }
}

/// Makes `r` (a dragged box) have width:height `k`, keeping the corner or
/// edge opposite the grip in place.
fn ratio_fit(r: Rect, start: Rect, grip: (i8, i8), k: f32) -> Rect {
    let (w, h) = (r.width(), r.height());
    let (nw, nh) = match grip {
        (0, _) => (h * k, h),
        (_, 0) => (w, w / k),
        _ => {
            let nw = w.max(h * k);
            (nw, nw / k)
        }
    };
    let c = start.center();
    let (left, right) = match grip.0 {
        g if g > 0 => (start.left(), start.left() + nw),
        g if g < 0 => (start.right() - nw, start.right()),
        _ => (c.x - nw / 2.0, c.x + nw / 2.0),
    };
    let (top, bottom) = match grip.1 {
        g if g > 0 => (start.top(), start.top() + nh),
        g if g < 0 => (start.bottom() - nh, start.bottom()),
        _ => (c.y - nh / 2.0, c.y + nh / 2.0),
    };
    Rect::from_min_max(pos2(left, top), pos2(right, bottom))
}

pub(super) fn grip_at(rect: Rect, p: Pos2, reach: f32) -> Option<Grip> {
    let axis = |v: f32, low: f32, high: f32| -> Option<i8> {
        if (v - low).abs() <= reach {
            Some(-1)
        } else if (v - high).abs() <= reach {
            Some(1)
        } else if v > low && v < high {
            Some(0)
        } else {
            None
        }
    };
    let x = axis(p.x, rect.left(), rect.right())?;
    let y = axis(p.y, rect.top(), rect.bottom())?;
    Some(if (x, y) == (0, 0) {
        Grip::Move
    } else {
        Grip::Edge(x, y)
    })
}
