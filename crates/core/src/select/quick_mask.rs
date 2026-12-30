//! Leaving Quick Mask mode: a selection that is everything, or nothing, is
//! stored as no selection at all.

use crate::doc::Document;
use crate::geom::IRect;
use crate::tile::Plane;

/// A selection of the whole canvas and nothing outside it. Selections always
/// read 0 outside what was written, so their bounds, the marching ants and
/// Delete see the real extent; a plane that reads 255 everywhere has no edge.
pub fn everything(canvas: IRect) -> Plane<u8> {
    let mut plane = Plane::new(0);
    plane.update_rect(canvas, |_, _, _| 255);
    plane
}

/// `plane` as a selection: unchanged if it reads 0 where nothing was
/// written, otherwise cut down to the canvas.
pub fn bounded(plane: Plane<u8>, canvas: IRect) -> Plane<u8> {
    if plane.fill() == 0 {
        return plane;
    }
    let mut out = Plane::new(0);
    out.write_rect(canvas, &plane.read_rect(canvas));
    out.prune();
    out
}

/// Drops a selection that covers the whole canvas, or none of it. True if the
/// document changed.
pub fn tidy(doc: &mut Document) -> bool {
    let Some(plane) = &doc.selection else {
        return false;
    };
    let data = plane.read_rect(doc.canvas());
    let all = data.iter().all(|&v| v == 255);
    let none = data.iter().all(|&v| v == 0);
    if all || none {
        doc.selection = None;
    }
    all || none
}

#[cfg(test)]
mod tests {
    use super::{bounded, everything};
    use crate::geom::IRect;
    use crate::tile::Plane;

    #[test]
    fn everything_reads_zero_off_the_canvas_and_has_canvas_bounds() {
        let canvas = IRect::new(0, 0, 800, 600);
        let plane = everything(canvas);
        assert_eq!((plane.get(799, 599), plane.get(800, 10)), (255, 0));
        assert_eq!(plane.bounds_where(|&v| v > 0), canvas);
    }

    #[test]
    fn bounded_cuts_a_plane_that_reads_selected_everywhere() {
        let canvas = IRect::new(0, 0, 600, 400);
        let mut plane = Plane::new(255);
        plane.set(10, 10, 0);
        let plane = bounded(plane, canvas);
        assert_eq!(
            (plane.get(10, 10), plane.get(500, 300), plane.get(700, 10)),
            (0, 255, 0)
        );
        assert_eq!(plane.bounds_where(|&v| v > 0), canvas);
    }
}
