//! Putting a layout from a file in order before it is used.

use super::layout::{Group, Layout, MAX_ICONS, MAX_WIDTH, MIN_BODY, MIN_ICONS, MIN_WIDTH, PanelId};

impl Layout {
    /// Every panel at most once (the first mention wins), nothing empty, and
    /// sizes a window can show.
    pub fn sanitised(mut self) -> Self {
        let fix = |v: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { lo };
        let mut seen: Vec<PanelId> = Vec::new();
        let mut tidy = |g: &mut Group| {
            g.tabs.retain(|t| {
                let fresh = !seen.contains(t);
                seen.push(*t);
                fresh
            });
            g.front = g.front.min(g.tabs.len().saturating_sub(1));
            g.height = fix(g.height, MIN_BODY, 4000.0);
        };
        for c in self.right.iter_mut().chain(&mut self.left) {
            c.groups.iter_mut().for_each(&mut tidy);
            c.width = fix(c.width, MIN_WIDTH, MAX_WIDTH);
            c.icon_width = fix(c.icon_width, MIN_ICONS, MAX_ICONS);
        }
        for f in &mut self.floats {
            tidy(&mut f.group);
            f.pos = f.pos.map(|v| fix(v, -2000.0, 8000.0));
            f.size = [fix(f.size[0], 180.0, 2000.0), fix(f.size[1], 90.0, 2000.0)];
        }
        for c in &mut self.closed {
            c.pos = c.pos.map(|v| fix(v, 0.0, 8000.0));
            c.size = [fix(c.size[0], 180.0, 2000.0), fix(c.size[1], 90.0, 2000.0)];
            c.group.height = fix(c.group.height, MIN_BODY, 4000.0);
        }
        self.closed.retain(|c| {
            let fresh = !seen.contains(&c.id);
            seen.push(c.id);
            fresh
        });
        self.prune();
        self
    }
}
