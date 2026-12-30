//! What the Liquify tools do to the mesh.

use super::{Brush, Mesh, Tool};

impl Mesh {
    /// Drags the picture under the brush from `from` to `to`.
    pub fn push(&mut self, from: (f32, f32), to: (f32, f32), brush: Brush) {
        self.along(from, to, brush, |v| v);
    }

    /// Moves the picture to the left of the way from `from` to `to`.
    pub fn push_left(&mut self, from: (f32, f32), to: (f32, f32), brush: Brush) {
        self.along(from, to, brush, |(x, y)| (y, -x));
    }

    fn along(
        &mut self,
        from: (f32, f32),
        to: (f32, f32),
        brush: Brush,
        way: impl Fn((f32, f32)) -> (f32, f32),
    ) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        // Short steps, so that a quick drag does not tear.
        let steps = (dx.hypot(dy) / (brush.radius * 0.25).max(1.0))
            .ceil()
            .max(1.0);
        let (vx, vy) = way((dx / steps, dy / steps));
        let k = brush.pressure;
        for i in 0..steps as usize {
            let t = i as f32 / steps;
            let at = (from.0 + dx * t, from.1 + dy * t);
            self.carry(at, brush, |_, w| [-vx * w * k, -vy * w * k]);
        }
    }

    /// One dab of a brush that acts where it stands.
    pub fn stamp(&mut self, tool: Tool, at: (f32, f32), brush: Brush) {
        let k = brush.rate * 0.08;
        match tool {
            Tool::ForwardWarp | Tool::PushLeft => {}
            Tool::Reconstruct => {
                let next = self.dab(at, brush, |i, _, w| {
                    let loose = 1.0 - self.frozen.get(i).copied().unwrap_or(0.0);
                    let left = 1.0 - (w * brush.rate * 0.3 * loose).min(1.0);
                    self.look[i].map(|v| v * left)
                });
                self.set(next, brush.pin);
            }
            Tool::Smooth => self.smooth(at, brush),
            Tool::Bloat | Tool::Pucker => {
                let sign = if tool == Tool::Bloat { -1.0 } else { 1.0 };
                self.carry(at, brush, |off, w| {
                    [sign * off.0 * w * k, sign * off.1 * w * k]
                });
            }
            Tool::TwirlClockwise | Tool::TwirlCounterclockwise => {
                self.carry(at, brush, |off, w| {
                    let way = if tool == Tool::TwirlClockwise {
                        -1.0
                    } else {
                        1.0
                    };
                    let (s, c) = (way * w * brush.rate * 0.12).sin_cos();
                    [off.0 * c - off.1 * s - off.0, off.0 * s + off.1 * c - off.1]
                })
            }
            Tool::Freeze | Tool::Thaw => {
                let hold = tool == Tool::Freeze;
                if self.frozen.is_empty() {
                    if !hold {
                        return;
                    }
                    self.frozen = vec![0.0; self.look.len()];
                }
                let next = self.dab(at, brush, |i, _, w| {
                    let (now, w) = (self.frozen[i], (w * 1.6).min(1.0));
                    if hold { now.max(w) } else { now.min(1.0 - w) }
                });
                next.into_iter().for_each(|(i, v)| self.frozen[i] = v);
            }
        }
    }

    fn smooth(&mut self, at: (f32, f32), brush: Brush) {
        let next = self.dab(at, brush, |i, _, w| {
            let (x, y) = (i % self.cols, i / self.cols);
            let (left, right) = (x.saturating_sub(1), (x + 1).min(self.cols - 1));
            let (up, down) = (y.saturating_sub(1), (y + 1).min(self.rows - 1));
            let around = [(left, y), (right, y), (x, up), (x, down)];
            let loose = 1.0 - self.frozen.get(i).copied().unwrap_or(0.0);
            std::array::from_fn(|k| {
                let mean: f32 = around
                    .iter()
                    .map(|(x, y)| self.look[y * self.cols + x][k])
                    .sum::<f32>()
                    / 4.0;
                self.look[i][k] + (mean - self.look[i][k]) * w * loose * brush.rate
            })
        });
        self.set(next, brush.pin);
    }

    /// Takes a share of everything back, 0 to 1.
    pub fn reconstruct(&mut self, share: f32) {
        for i in 0..self.look.len() {
            let loose = 1.0 - self.frozen.get(i).copied().unwrap_or(0.0);
            self.look[i] = self.look[i].map(|v| v * (1.0 - share * loose));
        }
    }
}
