//! The frozen parts, as a whole.

use super::Mesh;

/// What happens to the frozen parts when others are given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Replace,
    Add,
    Subtract,
    Intersect,
    /// What is in one of the two but not in both.
    Exclude,
}

impl Mesh {
    /// Lets everything go, holds everything, or swaps the two.
    pub fn freeze_all(&mut self, how: impl Fn(f32) -> f32) {
        self.freeze_with(|now, _| how(now));
    }

    /// Freezes by how much `part` says about each place, 0 to 1.
    pub fn freeze(&mut self, how: Hold, part: impl Fn(f32, f32) -> f32) {
        self.freeze_with(|now, (x, y)| {
            let new = part(x, y).clamp(0.0, 1.0);
            match how {
                Hold::Replace => new,
                Hold::Add => now.max(new),
                Hold::Subtract => now.min(1.0 - new),
                Hold::Intersect => now.min(new),
                Hold::Exclude => now + new - 2.0 * now * new,
            }
        });
    }

    fn freeze_with(&mut self, how: impl Fn(f32, (f32, f32)) -> f32) {
        let old = std::mem::take(&mut self.frozen);
        let place = |k: usize| {
            let (i, j) = (k % self.cols, k / self.cols);
            (i as f32 * self.step, j as f32 * self.step)
        };
        let new = (0..self.look.len()).map(|k| how(old.get(k).copied().unwrap_or(0.0), place(k)));
        self.frozen = new.collect();
        if self.frozen.iter().all(|v| *v == 0.0) {
            self.frozen.clear();
        }
    }
}
