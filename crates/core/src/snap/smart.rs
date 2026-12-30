//! Smart guides: alignment lines while something is moved.

use crate::geom::IRect;

/// One line of a smart guide: where it is and how far it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlignLine {
    pub vertical: bool,
    pub at: f32,
    pub from: f32,
    pub to: f32,
}

/// What `smart_align` found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Align {
    pub dx: f32,
    pub dy: f32,
    pub lines: Vec<AlignLine>,
}

fn marks(lo: i32, size: i32) -> [f32; 3] {
    [lo as f32, lo as f32 + size as f32 / 2.0, (lo + size) as f32]
}

/// Smart guides: moves `moving` the little needed for its edges or middle
/// to line up with those of `others`, and lists the lines to draw once it
/// has. Only alignment is found (no equal-spacing readout).
pub fn smart_align(moving: IRect, others: &[IRect], within: f32) -> Align {
    let pull = |across: bool| {
        let m = if across {
            marks(moving.x, moving.w)
        } else {
            marks(moving.y, moving.h)
        };
        let mut best: Option<f32> = None;
        for o in others {
            let o = if across {
                marks(o.x, o.w)
            } else {
                marks(o.y, o.h)
            };
            for (a, b) in m.iter().flat_map(|a| o.iter().map(move |b| (a, b))) {
                let by = b - a;
                if by.abs() <= within && best.is_none_or(|v| by.abs() < v.abs()) {
                    best = Some(by);
                }
            }
        }
        best.unwrap_or(0.0)
    };
    let (dx, dy) = (pull(true), pull(false));
    let moved = (moving.x as f32 + dx, moving.y as f32 + dy);
    let size = (moving.w as f32, moving.h as f32);
    let mut lines = Vec::new();
    for o in others {
        let (ox, oy) = (marks(o.x, o.w), marks(o.y, o.h));
        let (mx, my) = (
            marks(0, moving.w).map(|v| v + moved.0),
            marks(0, moving.h).map(|v| v + moved.1),
        );
        let (top, bottom) = (
            moved.1.min(o.y as f32),
            (moved.1 + size.1).max(o.bottom() as f32),
        );
        let (left, right) = (
            moved.0.min(o.x as f32),
            (moved.0 + size.0).max(o.right() as f32),
        );
        for (a, b) in mx.iter().flat_map(|a| ox.iter().map(move |b| (a, b))) {
            if (a - b).abs() < 0.5 {
                lines.push(AlignLine {
                    vertical: true,
                    at: *b,
                    from: top,
                    to: bottom,
                });
            }
        }
        for (a, b) in my.iter().flat_map(|a| oy.iter().map(move |b| (a, b))) {
            if (a - b).abs() < 0.5 {
                lines.push(AlignLine {
                    vertical: false,
                    at: *b,
                    from: left,
                    to: right,
                });
            }
        }
    }
    Align { dx, dy, lines }
}
