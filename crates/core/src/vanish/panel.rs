//! One flat piece of the sheet, and how the camera sees it.

use super::Side;
use super::matrix::{M3, V3, columns, inverse, send};

/// One plane of a sheet.
#[derive(Clone, Debug)]
pub struct Panel {
    /// Left, top, right and bottom on the sheet.
    pub area: [f64; 4],
    /// The directions of the sheet in space and where its (0, 0) would be.
    pub(super) across: V3,
    pub(super) down: V3,
    pub(super) origin: V3,
    pub(super) to: M3,
    pub(super) back: M3,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Camera {
    pub(super) f: f64,
    pub(super) center: (f64, f64),
}

impl Camera {
    /// The matrix for a plane that has these directions and origin.
    fn seen(self, across: V3, down: V3, origin: V3) -> M3 {
        let m = columns(across, down, origin);
        let (cx, cy) = self.center;
        [
            std::array::from_fn(|i| self.f * m[0][i] + cx * m[2][i]),
            std::array::from_fn(|i| self.f * m[1][i] + cy * m[2][i]),
            m[2],
        ]
    }
}

impl Panel {
    pub(super) fn new(
        camera: Camera,
        area: [f64; 4],
        (across, down, origin): (V3, V3, V3),
    ) -> Option<Self> {
        let to = camera.seen(across, down, origin);
        Some(Self {
            area,
            across,
            down,
            origin,
            back: inverse(&to)?,
            to,
        })
    }

    pub fn holds(&self, u: f64, v: f64) -> bool {
        let [l, t, r, b] = self.area;
        u >= l && u <= r && v >= t && v <= b
    }

    /// From the sheet to the picture, if it is in front of the camera.
    pub fn out(&self, u: f64, v: f64) -> Option<(f64, f64)> {
        let (x, y, z) = send(&self.to, u, v);
        (z > 1e-9).then_some((x, y))
    }

    /// From the picture to the sheet, as if the plane had no end.
    pub fn back(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let (u, v, _) = send(&self.back, x, y);
        let front = send(&self.to, u, v).2 > 1e-9;
        (front && u.is_finite() && v.is_finite()).then_some((u, v))
    }

    pub fn corners(&self) -> Option<[(f64, f64); 4]> {
        let [l, t, r, b] = self.area;
        Some([
            self.out(l, t)?,
            self.out(r, t)?,
            self.out(r, b)?,
            self.out(l, b)?,
        ])
    }

    /// The two ends of a side on the sheet.
    pub fn side(&self, side: Side) -> [(f64, f64); 2] {
        let [l, t, r, b] = self.area;
        match side {
            Side::Left => [(l, t), (l, b)],
            Side::Top => [(l, t), (r, t)],
            Side::Right => [(r, t), (r, b)],
            Side::Bottom => [(l, b), (r, b)],
        }
    }
}
