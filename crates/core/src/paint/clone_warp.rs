//! Scaled, turned and mirrored copies for the Clone Stamp and Healing Brush.

use crate::depth::Px;
use crate::geom::IRect;

/// How the copy is changed, about the place where the brush began: the
/// source point lands there, and everything else is scaled and turned
/// around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warp {
    /// Where the brush began, in canvas pixels.
    pub anchor: (f32, f32),
    /// 1.0 copies at the same size; 2.0 makes the copy twice as large.
    pub scale: f32,
    /// Clockwise on screen, in radians.
    pub angle: f32,
    /// Mirror the copy left to right before it is turned.
    pub flip: bool,
}

impl Warp {
    /// True when the copy is plain, so no resampling is needed.
    pub fn is_plain(&self) -> bool {
        (self.scale - 1.0).abs() < 1e-4 && self.angle.abs() < 1e-5 && !self.flip
    }

    /// Where the copy of canvas point `at` comes from, as an offset from the
    /// source point (that is, relative to where `anchor` is copied from).
    pub fn source_vector(&self, at: (f32, f32)) -> (f32, f32) {
        let (vx, vy) = (at.0 - self.anchor.0, at.1 - self.anchor.1);
        // Undo the turn, then the scale, then the mirror.
        let (sin, cos) = (-self.angle).sin_cos();
        let (x, y) = ((vx * cos - vy * sin), (vx * sin + vy * cos));
        let scale = self.scale.max(1e-3);
        let x = if self.flip { -x } else { x };
        (x / scale, y / scale)
    }
}

/// Samples `planes` (pixels of `have`, row by row) at the point `(x, y)` of
/// canvas space, mixing the four nearest pixels with their alpha.
pub fn sample(have: IRect, pixels: &[Px], x: f32, y: f32) -> Px {
    let (fx, fy) = (x - 0.5 - have.x as f32, y - 0.5 - have.y as f32);
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let at = |dx: i32, dy: i32| {
        let ix = (x0 as i32 + dx).clamp(0, have.w - 1) as usize;
        let iy = (y0 as i32 + dy).clamp(0, have.h - 1) as usize;
        pixels[iy * have.w as usize + ix]
    };
    let mut sum = [0.0f32; 4];
    for (dx, dy, weight) in [
        (0, 0, (1.0 - tx) * (1.0 - ty)),
        (1, 0, tx * (1.0 - ty)),
        (0, 1, (1.0 - tx) * ty),
        (1, 1, tx * ty),
    ] {
        let p = at(dx, dy);
        for k in 0..3 {
            sum[k] += p[k] * p[3] * weight;
        }
        sum[3] += p[3] * weight;
    }
    if sum[3] <= 0.0 {
        return [0.0; 4];
    }
    [
        sum[0] / sum[3],
        sum[1] / sum[3],
        sum[2] / sum[3],
        sum[3].min(1.0),
    ]
}
