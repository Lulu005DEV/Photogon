//! Reading the mesh: where places go, and how well they are held.

use super::*;

impl Mesh {
    /// The displacement at a canvas position, from the four nearest nodes.
    pub fn at(&self, x: f32, y: f32) -> [f32; 2] {
        let (gx, gy) = (x / self.step, y / self.step);
        let (i, j) = (
            (gx.floor().max(0.0) as usize).min(self.cols - 2),
            (gy.floor().max(0.0) as usize).min(self.rows - 2),
        );
        let (fx, fy) = (
            (gx - i as f32).clamp(0.0, 1.0),
            (gy - j as f32).clamp(0.0, 1.0),
        );
        let n = |a: usize, b: usize| self.look[b * self.cols + a];
        std::array::from_fn(|k| {
            let top = n(i, j)[k] * (1.0 - fx) + n(i + 1, j)[k] * fx;
            let bottom = n(i, j + 1)[k] * (1.0 - fx) + n(i + 1, j + 1)[k] * fx;
            top * (1.0 - fy) + bottom * fy
        })
    }

    /// How much the place (`x`, `y`) is held, 0 to 1.
    pub fn held(&self, x: f32, y: f32) -> f32 {
        if self.frozen.is_empty() {
            return 0.0;
        }
        let near = |v: f32, n: usize| ((v / self.step).round().max(0.0) as usize).min(n - 1);
        self.frozen[near(y, self.rows) * self.cols + near(x, self.cols)]
    }

    /// Whether anything is frozen.
    pub fn is_held(&self) -> bool {
        !self.frozen.is_empty()
    }

    /// Whether the lists fit the size, for what came from a file.
    pub(super) fn is_sound(&self) -> bool {
        let n = self.cols.checked_mul(self.rows);
        self.step >= 1.0
            && self.cols >= 2
            && self.rows >= 2
            && n == Some(self.look.len())
            && (self.frozen.is_empty() || n == Some(self.frozen.len()))
    }

    /// How many nodes there are across and down, and how far apart.
    pub fn grid(&self) -> (usize, usize, f32) {
        (self.cols, self.rows, self.step)
    }

    /// Where node (`i`, `j`) looks from its place, and how much it is held.
    pub fn node(&self, i: usize, j: usize) -> ([f32; 2], f32) {
        let k = j * self.cols + i;
        (self.look[k], self.frozen.get(k).copied().unwrap_or(0.0))
    }

    /// Where the picture that was at (`x`, `y`) is now.
    pub fn moved(&self, x: f32, y: f32) -> (f32, f32) {
        let mut q = (x, y);
        for _ in 0..6 {
            let d = self.at(q.0, q.1);
            q = (x - d[0], y - d[1]);
        }
        q
    }

    /// The same strokes on a picture of another size.
    pub fn fitted(&self, width: i32, height: i32) -> Self {
        if (width, height) == (self.width, self.height) {
            return self.clone();
        }
        let mut out = Self::new(width, height);
        let by = [
            width as f32 / self.width.max(1) as f32,
            height as f32 / self.height.max(1) as f32,
        ];
        let held = !self.frozen.is_empty();
        for k in 0..out.look.len() {
            let x = (k % out.cols) as f32 * out.step / by[0];
            let y = (k / out.cols) as f32 * out.step / by[1];
            let d = self.at(x, y);
            out.look[k] = [d[0] * by[0], d[1] * by[1]];
            if held {
                let now = self.held(x, y);
                out.frozen.push(now);
            }
        }
        out
    }
}
