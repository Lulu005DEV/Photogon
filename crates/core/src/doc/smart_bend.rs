//! How a smart object is bent before it is put on the canvas. The bend is
//! kept, not its result, so bending again starts from the original.

use kurbo::{Affine, Point};
use serde::{Deserialize, Serialize};

use super::smart::SmartSpec;
use crate::geom::IRect;
use crate::transform::{Deform, Lattice, Mesh, quad_mesh};

/// Cells a side of the meshes that stand for a bend.
const CORNER_CELLS: usize = 24;
const SURFACE_CELLS: usize = 60;

/// Every place is in pixels of the original; the smart object's transform
/// then puts it on the canvas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Bend {
    /// Skew, Distort and Perspective: where the corners went, top left first
    /// and clockwise.
    Corners([[f64; 2]; 4]),
    /// Warp.
    Surface(Lattice),
    /// Anything else: where the points of an even grid over the original went.
    Points { cols: usize, points: Vec<[f64; 2]> },
}

fn moved(map: Affine, p: [f64; 2]) -> [f64; 2] {
    let q = map * Point::new(p[0], p[1]);
    [q.x, q.y]
}

/// An even grid over `size`, row by row.
fn even(size: IRect, cols: usize, rows: usize) -> Vec<[f64; 2]> {
    let at = |i: usize, n: usize, long: i32| i as f64 / (n - 1) as f64 * f64::from(long);
    (0..rows)
        .flat_map(|y| (0..cols).map(move |x| (x, y)))
        .map(|(x, y)| [at(x, cols, size.w), at(y, rows, size.h)])
        .collect()
}

impl Bend {
    /// The same bend with `map` after it.
    pub fn then(&self, map: Affine) -> Self {
        match self {
            Self::Corners(q) => Self::Corners(q.map(|p| moved(map, p))),
            Self::Surface(l) => Self::Surface(l.moved(map)),
            Self::Points { cols, points } => Self::Points {
                cols: *cols,
                points: points.iter().map(|&p| moved(map, p)).collect(),
            },
        }
    }

    /// The mesh from an original of `size` to where the bend takes it.
    fn mesh(&self, size: IRect) -> Option<Mesh> {
        match self {
            Self::Corners(q) => quad_mesh(size, &q.map(|p| (p[0], p[1])), CORNER_CELLS),
            Self::Surface(l) => l.mesh(size, SURFACE_CELLS),
            Self::Points { cols, points } => {
                let rows = points.len() / (*cols).max(1);
                if *cols < 2 || rows < 2 {
                    return None;
                }
                Mesh::new(*cols, rows, even(size, *cols, rows), points.clone())
            }
        }
    }

    /// The upright box round where an original of `size` lands.
    pub fn frame(&self, size: IRect) -> [f64; 4] {
        let points = self.mesh(size).map(|m| m.dst).unwrap_or_default();
        points.iter().fold(
            [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
            |[x0, y0, x1, y1], p| [x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1])],
        )
    }
}

impl SmartSpec {
    /// The way from an original of `size` to the canvas.
    pub fn deform(&self, size: IRect) -> Option<Deform> {
        let place = Affine::new(self.transform);
        match &self.bend {
            None => Some(Deform::Affine(place)),
            Some(bend) => bend.then(place).mesh(size).map(Deform::from),
        }
    }

    /// Bends the smart object, as it lies on the canvas, by `mesh` as well.
    pub fn bend_by(&mut self, mesh: &Mesh, size: IRect) {
        const SIDE: usize = 33;
        let place = Affine::new(self.transform);
        if place.determinant().abs() < 1e-9 || size.is_empty() {
            return;
        }
        let start = match self.deform(size) {
            Some(Deform::Mesh(now)) => now,
            _ => match Mesh::new(
                SIDE,
                SIDE,
                even(size, SIDE, SIDE),
                even(size, SIDE, SIDE)
                    .iter()
                    .map(|&p| moved(place, p))
                    .collect(),
            ) {
                Some(plain) => std::sync::Arc::new(plain),
                None => return,
            },
        };
        let back = place.inverse();
        self.bend = Some(Bend::Points {
            cols: start.cols,
            points: start
                .dst
                .iter()
                .map(|&p| moved(back, mesh.carry(p)))
                .collect(),
        });
    }

    /// Goes from an original of size `old` to one of size `new`: the middle
    /// and the scale stay.
    pub fn resized(&mut self, old: IRect, new: IRect) {
        let (from, new) = (old, (f64::from(new.w), f64::from(new.h)));
        let old = (f64::from(old.w), f64::from(old.h));
        if let Some(bend) = &self.bend {
            // Stretched about the middle of what the bend covers.
            let [x0, y0, x1, y1] = bend.frame(from);
            let middle = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
            let map = Affine::translate(middle)
                * Affine::scale_non_uniform(new.0 / old.0.max(1.0), new.1 / old.1.max(1.0))
                * Affine::translate((-middle.0, -middle.1));
            self.bend = Some(bend.then(map));
            return;
        }
        let by = ((old.0 - new.0) / 2.0, (old.1 - new.1) / 2.0);
        self.transform = (Affine::new(self.transform) * Affine::translate(by)).as_coeffs();
    }

    /// Reset Transform: the original's own size, upright and unbent, with its
    /// middle where it is now.
    pub fn reset(&mut self, size: IRect) {
        let place = Affine::new(self.transform);
        let (w, h) = (f64::from(size.w), f64::from(size.h));
        let middle = match &self.bend {
            Some(bend) => {
                let [x0, y0, x1, y1] = bend.frame(size);
                Point::new((x0 + x1) / 2.0, (y0 + y1) / 2.0)
            }
            None => Point::new(w / 2.0, h / 2.0),
        };
        let at = place * middle;
        let (x, y) = ((at.x - w / 2.0).round(), (at.y - h / 2.0).round());
        (self.transform, self.bend) = ([1.0, 0.0, 0.0, 1.0, x, y], None);
    }

    /// Whether Reset Transform would do anything.
    pub fn is_transformed(&self) -> bool {
        let [a, b, c, d, ..] = self.transform;
        self.bend.is_some() || (a, b, c, d) != (1.0, 0.0, 0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: IRect = IRect {
        x: 0,
        y: 0,
        w: 100,
        h: 50,
    };

    fn spec() -> SmartSpec {
        SmartSpec::new(1, [2.0, 0.0, 0.0, 2.0, 10.0, 20.0])
    }

    fn end(s: &SmartSpec) -> IRect {
        match s.deform(SIZE) {
            Some(Deform::Mesh(m)) => m.dest_rect(),
            Some(Deform::Affine(a)) => crate::transform::mapped_rect(SIZE, a),
            None => IRect::EMPTY,
        }
    }

    #[test]
    fn a_bend_that_changes_nothing_is_where_the_object_was() {
        let mut s = spec();
        let before = end(&s);
        assert_eq!(before, IRect::new(10, 20, 200, 100));
        let corners = [[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]];
        s.bend = Some(Bend::Corners(corners));
        assert_eq!(end(&s), before);
        s.bend = Some(Bend::Surface(Lattice::even(SIZE)));
        assert_eq!(end(&s), before);
        s.reset(SIZE);
        assert_eq!(end(&s), IRect::new(60, 45, 100, 50));
        assert!(!s.is_transformed());
    }

    #[test]
    fn a_second_bend_goes_on_from_the_first() {
        let mut s = spec();
        let canvas = IRect::new(0, 0, 400, 200);
        // Everything twice as far from the left edge.
        let wide = quad_mesh(
            canvas,
            &[(0.0, 0.0), (800.0, 0.0), (800.0, 200.0), (0.0, 200.0)],
            4,
        );
        let Some(wide) = wide else {
            panic!("no mesh");
        };
        s.bend_by(&wide, SIZE);
        assert_eq!(end(&s), IRect::new(20, 20, 400, 100));
        s.bend_by(&wide, SIZE);
        assert_eq!(end(&s), IRect::new(40, 20, 800, 100));
        // A new picture of another size keeps the middle.
        let half = IRect::new(0, 0, 50, 50);
        s.resized(SIZE, half);
        let now = s.deform(half).map(|d| match d {
            Deform::Mesh(m) => m.dest_rect(),
            Deform::Affine(_) => IRect::EMPTY,
        });
        assert_eq!(now, Some(IRect::new(240, 20, 400, 100)));
    }
}
