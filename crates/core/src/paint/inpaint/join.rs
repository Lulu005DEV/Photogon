//! Making pieces of the matches, before the pixels are copied.

use super::matcher::{Field, Matcher, NONE};

/// How much worse a neighbour's match may be and still be taken.
const ABOUT_AS_GOOD: f32 = 1.25;

impl Matcher<'_> {
    /// Lets a target go along with a neighbour whose match is about as good
    /// as its own, so that whole pieces are copied and keep their grain.
    pub fn join(&self, field: &mut Field, forward: bool) {
        let w = self.g.w;
        let step: i64 = if forward { 1 } else { -1 };
        let all = self.targets.len();
        for i in 0..all {
            let t = self.targets[if forward { i } else { all - 1 - i }];
            let (x, y) = (i64::from(t[0]), i64::from(t[1]));
            let at = y as usize * w + x as usize;
            let most = self.dist(t, field[at], f32::MAX) * ABOUT_AS_GOOD;
            let mut best = None;
            for (nx, ny) in [(x - step, y), (x, y - step)] {
                if nx < 0 || ny < 0 || nx as usize >= w || ny as usize >= self.g.h {
                    continue;
                }
                let n = field[ny as usize * w + nx as usize];
                let c = [i64::from(n[0]) + (x - nx), i64::from(n[1]) + (y - ny)];
                if n == NONE || !self.usable(c[0], c[1]) {
                    continue;
                }
                let c = [c[0] as u16, c[1] as u16];
                let d = self.dist(t, c, most);
                if d <= most && best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, c));
                }
            }
            if let Some((_, c)) = best {
                field[at] = c;
            }
        }
    }
}
