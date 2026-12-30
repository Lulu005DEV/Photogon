//! Outlines that fall on whole pixels.

use tiny_skia::{Path, PathSegment, Point, Transform};

/// A line one pixel wide along the edge between pixels would cover half of
/// two rows. Level and upright ones are moved by half a pixel, down and to the
/// right as in Photoshop, and cover one. Wider ones stay where they are.
pub(super) fn onto_pixels(path: &Path, width: f32, shift: Transform) -> Transform {
    let whole = |v: f32| (v - v.round()).abs() < 1e-3;
    if (width - 1.0).abs() > 1e-3 {
        return shift;
    }
    let (mut start, mut at) = (Point::zero(), Point::zero());
    let (mut level, mut upright) = (false, false);
    for segment in path.segments() {
        let to = match segment {
            PathSegment::MoveTo(p) => {
                (start, at) = (p, p);
                continue;
            }
            PathSegment::LineTo(p) => p,
            PathSegment::Close => start,
            _ => return shift,
        };
        let from = std::mem::replace(&mut at, to);
        if from == to {
            continue;
        }
        if from.y == to.y && whole(to.y) {
            level = true;
        } else if from.x == to.x && whole(to.x) {
            upright = true;
        } else {
            return shift;
        }
    }
    let by = |on: bool| if on { 0.5 } else { 0.0 };
    shift.pre_translate(by(upright), by(level))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{PathBuilder, Rect};

    fn moved(path: &Path, width: f32) -> (f32, f32) {
        let t = onto_pixels(path, width, Transform::identity());
        (t.tx, t.ty)
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn only_hairlines_on_whole_edges_move() {
        let rect = |x, w| PathBuilder::from_rect(Rect::from_xywh(x, 3.0, w, 24.0).unwrap());
        assert_eq!(moved(&rect(4.0, 24.0), 1.0), (0.5, 0.5));
        assert_eq!(moved(&rect(4.0, 24.0), 3.0), (0.0, 0.0));
        assert_eq!(moved(&rect(4.3, 24.0), 1.0), (0.0, 0.0));
        let mut line = PathBuilder::new();
        line.move_to(2.0, 5.0);
        line.line_to(20.0, 5.0);
        assert_eq!(moved(&line.finish().unwrap(), 1.0), (0.0, 0.5));
        let round = PathBuilder::from_circle(10.0, 10.0, 5.0).unwrap();
        assert_eq!(moved(&round, 1.0), (0.0, 0.0));
    }
}
