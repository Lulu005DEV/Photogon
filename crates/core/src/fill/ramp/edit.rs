//! Changing a ramp's stops.

use super::{Clear, ColorRamp, Stop};

impl ColorRamp {
    /// The same colours in the opposite order.
    pub fn reverse(&mut self) {
        // A middle belongs to the gap after its stop, so it moves over.
        let turned = |mids: Vec<f32>| -> Vec<f32> {
            let gaps = mids.len().saturating_sub(1);
            let back = mids[..gaps].iter().rev().map(|m| 1.0 - m);
            back.chain([0.5]).collect()
        };
        let mids = turned(self.stops.iter().map(|s| s.mid).collect());
        self.stops.reverse();
        for (s, mid) in self.stops.iter_mut().zip(mids) {
            (s.pos, s.mid) = (1.0 - s.pos, mid);
        }
        if !self.clear.is_empty() {
            let mids = turned(self.clear.iter().map(|c| c.mid).collect());
            self.clear.reverse();
            for (c, mid) in self.clear.iter_mut().zip(mids) {
                (c.pos, c.mid) = (1.0 - c.pos, mid);
            }
        }
    }

    /// Adds a stop at `pos` coloured as the ramp is there; returns its index.
    pub fn insert(&mut self, pos: f32) -> usize {
        let pos = pos.clamp(0.0, 1.0);
        let p = self.at(pos);
        let color = [0, 1, 2, 3].map(|i| (p[i] * 255.0).round().clamp(0.0, 255.0) as u8);
        let at = self
            .stops
            .iter()
            .position(|s| s.pos > pos)
            .unwrap_or(self.stops.len());
        self.stops.insert(at, Stop::new(pos, color));
        at
    }

    /// Removes a stop, unless that would leave fewer than two.
    pub fn remove(&mut self, index: usize) -> bool {
        let can = self.stops.len() > 2 && index < self.stops.len();
        if can {
            self.stops.remove(index);
        }
        can
    }

    /// Moves a stop, but not past its neighbours, so the order never changes.
    pub fn move_stop(&mut self, index: usize, pos: f32) {
        let last = self.stops.len().saturating_sub(1);
        let low = if index == 0 {
            0.0
        } else {
            self.stops[index - 1].pos
        };
        let high = if index >= last {
            1.0
        } else {
            self.stops[index + 1].pos
        };
        if let Some(s) = self.stops.get_mut(index) {
            s.pos = pos.clamp(low, high.max(low));
        }
    }

    /// The opacity stops as stops of their own, to be changed. The colours'
    /// own opacity no longer counts then.
    fn own_clear(&mut self) -> &mut Vec<Clear> {
        self.clear = self.opacity_stops();
        &mut self.clear
    }

    pub fn edit_clear(&mut self, index: usize, change: impl FnOnce(&mut Clear)) {
        if let Some(c) = self.own_clear().get_mut(index) {
            change(c);
        }
    }

    /// Moves an opacity stop, not past its neighbours.
    pub fn move_clear(&mut self, index: usize, pos: f32) {
        let all = self.own_clear();
        let low = index.checked_sub(1).map_or(0.0, |i| all[i].pos);
        let high = all.get(index + 1).map_or(1.0, |c| c.pos);
        if let Some(c) = all.get_mut(index) {
            c.pos = pos.clamp(low, high.max(low));
        }
    }

    /// Adds an opacity stop as solid as the ramp is there; returns its index.
    pub fn insert_clear(&mut self, pos: f32) -> usize {
        let pos = pos.clamp(0.0, 1.0);
        let opacity = self.at(pos)[3];
        let all = self.own_clear();
        let at = all.partition_point(|c| c.pos <= pos);
        let mid = 0.5;
        all.insert(at, Clear { pos, opacity, mid });
        at
    }

    /// Removes an opacity stop, unless that would leave fewer than two.
    pub fn remove_clear(&mut self, index: usize) -> bool {
        let all = self.own_clear();
        let can = all.len() > 2 && index < all.len();
        if can {
            all.remove(index);
        }
        can
    }
}
