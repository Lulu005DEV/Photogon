//! Which artboard a layer stands on.

use super::{Document, LayerId};
use crate::transform::transform_bounds_whole;

impl Document {
    /// Puts layers that were moved into the artboard they now lie on most,
    /// or out of one they left. True if any changed places.
    pub fn nest_in_artboards(&mut self, ids: &[LayerId]) -> bool {
        let boards = self.artboards();
        if boards.is_empty() {
            return false;
        }
        let mut done = false;
        for id in self.stacked(ids) {
            let parent = self.parent_of(id);
            let free = parent.is_none_or(|p| boards.contains(&p));
            if !free || boards.contains(&id) || self.is_background(id) {
                continue;
            }
            let Some(area) = transform_bounds_whole(self, id) else {
                continue;
            };
            let over = |b: LayerId| {
                let board = self.artboard(b).map(|b| b.rect());
                board.map_or(0, |r| r.intersect(area).area())
            };
            let best = boards.iter().rev().map(|&b| (over(b), b));
            let best = best.max_by_key(|&(n, b)| (n, Some(b) == parent));
            let to = best.filter(|b| b.0 > 0).map(|b| b.1);
            if to == parent {
                continue;
            }
            let index = self.siblings(to).len();
            self.move_layer(id, to, index);
            done = true;
        }
        done
    }

    /// While layers are dragged: each stands on the artboard it is over, and
    /// goes back to its old place when it comes home. `base` is the document
    /// before they were picked up.
    pub fn carry_over_artboards(&mut self, ids: &[LayerId], base: &Document) {
        if self.artboards().is_empty() {
            return;
        }
        for id in base.stacked(ids) {
            let home = base.parent_of(id);
            if self.parent_of(id) != home {
                let at = base.siblings(home).iter().position(|&i| i == id);
                self.move_layer(id, home, at.unwrap_or(0));
            }
        }
        self.nest_in_artboards(ids);
        for &id in ids {
            let on = self.parent_of(id);
            if on != base.parent_of(id) {
                self.open(on);
            }
        }
    }

    /// Puts a layer that was just drawn on the artboard under the point where
    /// it was started, or outside them all.
    pub fn stand_on_board(&mut self, id: LayerId, (x, y): (f32, f32)) {
        if self.artboards().is_empty() {
            return;
        }
        let to = self.artboard_at(x.floor() as i32, y.floor() as i32);
        let mut home = self.parent_of(id);
        while let Some(group) = home.filter(|&g| self.artboard(g).is_none()) {
            home = self.parent_of(group);
        }
        if home != to {
            let index = self.siblings(to).len();
            self.open(to);
            self.move_layer(id, to, index);
            self.active = Some(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Layer;
    use crate::geom::IRect;

    #[test]
    fn new_layers_go_on_the_active_board_or_the_one_they_are_drawn_on() {
        let mut doc = Document::empty(300, 80);
        let one = doc.add_artboard(IRect::new(0, 0, 100, 80), None);
        let two = doc.add_artboard(IRect::new(150, 0, 100, 80), None);
        doc.active = Some(one);
        let layer = Layer::raster(doc.allocate_id(), "New");
        let id = doc.insert_above_active(layer);
        assert_eq!(doc.parent_of(id), Some(one));
        doc.stand_on_board(id, (200.0, 10.0));
        assert_eq!(doc.parent_of(id), Some(two));
        doc.stand_on_board(id, (120.0, 10.0));
        assert_eq!(doc.parent_of(id), None);
        // A copied artboard stands beside the others.
        let clip = doc.copy_layers(&[two]).unwrap();
        let made = doc.paste_layers(&clip);
        assert_eq!(doc.parent_of(made[0]), None);
    }

    #[test]
    fn a_dragged_layer_stands_on_what_it_is_over_and_finds_its_place_again() {
        let mut doc = Document::empty(300, 80);
        let one = doc.add_artboard(IRect::new(0, 0, 100, 80), None);
        let two = doc.add_artboard(IRect::new(150, 0, 100, 80), None);
        doc.active = Some(one);
        let made = ["Low", "High"].map(|name| {
            let mut layer = Layer::raster(doc.allocate_id(), name);
            layer.pixels.set8(10, 10, [255, 0, 0, 255]);
            doc.insert_above_active(layer)
        });
        let base = doc.clone();
        doc.translate_layer(made[0], 160, 0);
        doc.carry_over_artboards(&made[..1], &base);
        assert_eq!(doc.parent_of(made[0]), Some(two));
        doc.translate_layer(made[0], -160, 0);
        doc.carry_over_artboards(&made[..1], &base);
        assert_eq!(doc.siblings(Some(one)), made);
    }
}
