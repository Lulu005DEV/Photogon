//! Drawing an upright box and pulling it by its handles, for frames and
//! artboards.

use egui::{CursorIcon, Pos2, Rect, Vec2, pos2, vec2};

/// A handle that is held: -1, 0 or 1 on each axis from the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxDrag {
    pub hold: (f32, f32),
    start: Rect,
}

const HANDLES: [(f32, f32); 8] = [
    (-1.0, -1.0),
    (0.0, -1.0),
    (1.0, -1.0),
    (1.0, 0.0),
    (1.0, 1.0),
    (0.0, 1.0),
    (-1.0, 1.0),
    (-1.0, 0.0),
];

/// Where the handles of a box are.
pub fn handles(r: Rect) -> [Pos2; 8] {
    HANDLES.map(|(x, y)| r.center() + r.size() / 2.0 * vec2(x, y))
}

/// The handle of `r` within `reach` of the point.
pub fn hold_at(r: Rect, at: Pos2, reach: f32) -> Option<BoxDrag> {
    let found = handles(r).into_iter().zip(HANDLES);
    let (_, hold) = found
        .filter(|(p, _)| p.distance(at) <= reach)
        .min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)))?;
    Some(BoxDrag { hold, start: r })
}

impl BoxDrag {
    /// The box with the handle at `at`, on whole pixels. `square` keeps the
    /// proportions, `centred` keeps the middle.
    pub fn to(&self, at: Pos2, square: bool, centred: bool) -> Rect {
        let (r, (hx, hy)) = (self.start, self.hold);
        let fixed = if centred {
            r.center()
        } else {
            r.center() - r.size() / 2.0 * vec2(hx, hy)
        };
        let times = if centred { 2.0 } else { 1.0 };
        let mut size = r.size();
        if hx != 0.0 {
            size.x = ((at.x - fixed.x) * hx * times).max(1.0);
        }
        if hy != 0.0 {
            size.y = ((at.y - fixed.y) * hy * times).max(1.0);
        }
        if square {
            let by = match (hx != 0.0, hy != 0.0) {
                (true, true) => (size.x / r.width()).max(size.y / r.height()),
                (true, false) => size.x / r.width(),
                _ => size.y / r.height(),
            };
            size = r.size() * by;
        }
        let size = size.round().max(Vec2::splat(1.0));
        let middle = if centred {
            fixed
        } else {
            fixed + size / 2.0 * vec2(hx, hy)
        };
        let corner = (middle - size / 2.0).round();
        Rect::from_min_size(corner, size)
    }

    pub fn cursor(&self) -> CursorIcon {
        match self.hold {
            (0.0, _) => CursorIcon::ResizeVertical,
            (_, 0.0) => CursorIcon::ResizeHorizontal,
            (x, y) if x == y => CursorIcon::ResizeNwSe,
            _ => CursorIcon::ResizeNeSw,
        }
    }
}

/// A new box from one corner to the other. `square` makes both sides the
/// same, `centred` has it grow from its middle.
pub fn drawn(from: Pos2, to: Pos2, square: bool, centred: bool) -> Rect {
    let mut by = to - from;
    if square {
        let side = by.x.abs().max(by.y.abs());
        let sign = |v: f32| if v < 0.0 { -side } else { side };
        by = vec2(sign(by.x), sign(by.y));
    }
    let (a, b) = if centred {
        (from - by, from + by)
    } else {
        (from, from + by)
    };
    let r = Rect::from_two_pos(a, b);
    let round = |p: Pos2| pos2(p.x.round(), p.y.round());
    Rect::from_min_max(round(r.min), round(r.max))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_pull_their_sides() {
        let r = Rect::from_min_max(pos2(10.0, 10.0), pos2(50.0, 30.0));
        let hold = hold_at(r, pos2(51.0, 29.0), 3.0);
        let Some(hold) = hold else {
            panic!("no handle");
        };
        assert_eq!(hold.hold, (1.0, 1.0));
        let to = hold.to(pos2(90.0, 40.0), false, false);
        assert_eq!(to, Rect::from_min_max(pos2(10.0, 10.0), pos2(90.0, 40.0)));
        let even = hold.to(pos2(90.0, 40.0), true, false);
        assert_eq!(even.size(), vec2(80.0, 40.0));
        let middle = hold.to(pos2(60.0, 30.0), false, true);
        assert_eq!(middle.center(), r.center());
        assert!(hold_at(r, pos2(30.0, 20.0), 3.0).is_none());
    }

    #[test]
    fn shift_draws_squares() {
        let r = drawn(pos2(10.0, 10.0), pos2(4.0, 30.0), true, false);
        assert_eq!(r, Rect::from_min_max(pos2(-10.0, 10.0), pos2(10.0, 30.0)));
    }
}
