//! Where artboards lie: adding one beside another, moving and resizing them,
//! and the canvas that follows them.

use super::{Artboard, Document, LayerId};
use crate::color::{Rgba8, WHITE};
use crate::geom::IRect;
use crate::transform::{crop, transform_bounds_whole};

/// The side of an artboard on which another one is added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Above,
    Below,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Above, Self::Below];
}

/// Space left between artboards.
pub(super) const GAP: i32 = 64;

impl Document {
    pub fn artboard(&self, id: LayerId) -> Option<Artboard> {
        self.layer(id)?.props.artboard
    }

    /// The topmost artboard with the point on it.
    pub fn artboard_at(&self, x: i32, y: i32) -> Option<LayerId> {
        let boards = self.artboards().into_iter().rev();
        boards
            .filter(|&id| self.is_shown(id))
            .find(|&id| self.artboard(id).is_some_and(|b| b.rect().contains(x, y)))
    }

    /// An empty artboard at `rect`, above the other layers. The canvas stays
    /// as it is; see [`Self::fit_canvas_to_artboards`].
    pub fn add_artboard(&mut self, rect: IRect, background: Option<Rgba8>) -> LayerId {
        let board = Artboard {
            x: rect.x,
            y: rect.y,
            w: rect.w.max(1) as u32,
            h: rect.h.max(1) as u32,
            background,
        };
        self.free_background();
        let name = self.unique_name("Artboard");
        let layer = self.make_artboard(&name, board);
        self.insert_top(layer)
    }

    /// A picture made of artboards has no Background, which would fill all
    /// the room between them.
    pub(super) fn free_background(&mut self) {
        if self.background().is_some() {
            self.layer_from_background("Layer 0");
        }
    }

    /// Another artboard of the same size on one side of `id`, past any that
    /// are there already. With `copy` it has the same layers in it.
    pub fn artboard_beside(&mut self, id: LayerId, side: Side, copy: bool) -> Option<LayerId> {
        let from = self.artboard(id)?;
        let taken: Vec<IRect> = self
            .artboards()
            .into_iter()
            .filter_map(|b| Some(self.artboard(b)?.rect()))
            .collect();
        let mut to = from.rect();
        loop {
            let (dx, dy) = match side {
                Side::Left => (-to.w - GAP, 0),
                Side::Right => (to.w + GAP, 0),
                Side::Above => (0, -to.h - GAP),
                Side::Below => (0, to.h + GAP),
            };
            to = to.translate(dx, dy);
            if !taken.iter().any(|t| !t.intersect(to).is_empty()) {
                break;
            }
        }
        if !copy {
            return Some(self.add_artboard(to, from.background));
        }
        let made = self.duplicate(id)?;
        self.translate_layer(made, to.x - from.x, to.y - from.y);
        Some(made)
    }

    /// Moves an artboard with its layers, or changes its size around them.
    pub fn set_artboard_rect(&mut self, id: LayerId, to: IRect) -> bool {
        let Some(now) = self.artboard(id).map(|b| b.rect()) else {
            return false;
        };
        if to == now || to.is_empty() {
            return false;
        }
        if (to.w, to.h) == (now.w, now.h) {
            self.translate_layer(id, to.x - now.x, to.y - now.y);
            return true;
        }
        if let Some(b) = self.layer_mut(id).and_then(|l| l.props.artboard.as_mut()) {
            (b.x, b.y, b.w, b.h) = (to.x, to.y, to.w as u32, to.h as u32);
        }
        true
    }

    /// Makes the canvas just big enough for every artboard and for what lies
    /// beside them. Gives back how far everything moved on the canvas.
    pub fn fit_canvas_to_artboards(&mut self) -> (i32, i32) {
        let boards = self.artboards();
        let Some(all) = boards
            .iter()
            .filter_map(|&id| Some(self.artboard(id)?.rect()))
            .reduce(|a, b| a.union(b))
        else {
            return (0, 0);
        };
        let canvas = self.canvas();
        let others = self.root().iter().filter(|id| !boards.contains(id));
        let wanted = others
            .filter_map(|&id| transform_bounds_whole(self, id))
            .map(|r| r.intersect(canvas))
            .filter(|r| !r.is_empty())
            .fold(all, |all, r| all.union(r));
        if wanted == canvas || !crop(self, wanted, false) {
            return (0, 0);
        }
        (-wanted.x, -wanted.y)
    }

    /// Where the next artboard goes when it is not drawn: right of the last.
    pub fn next_artboard(&self, w: u32, h: u32) -> IRect {
        let boards = self.artboards();
        let rects = boards.iter().filter_map(|&id| self.artboard(id));
        let last = rects.map(|a| a.rect()).max_by_key(IRect::right);
        let last = last.unwrap_or_else(|| self.canvas());
        IRect::new(last.right() + GAP, last.y, w.max(1) as i32, h.max(1) as i32)
    }

    /// An empty artboard to the right of the others. The canvas grows to hold it.
    pub fn new_artboard(&mut self, w: u32, h: u32) -> LayerId {
        let rect = self.next_artboard(w, h);
        let id = self.add_artboard(rect, Some(WHITE));
        self.fit_canvas_to_artboards();
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Layer;

    fn board(doc: &Document, id: LayerId) -> IRect {
        doc.artboard(id).map_or(IRect::EMPTY, |b| b.rect())
    }

    #[test]
    fn a_copy_beside_has_the_same_layers_and_the_canvas_grows_up() {
        let mut doc = Document::empty(100, 80);
        let mut layer = Layer::raster(doc.allocate_id(), "Dot");
        layer.pixels.set8(10, 10, [255, 0, 0, 255]);
        let dot = doc.insert_top(layer);
        let one = doc.artboard_from_layers(&[dot]).unwrap_or(LayerId(0));
        let two = doc.artboard_beside(one, Side::Above, true);
        let two = two.unwrap_or(LayerId(0));
        assert_eq!(board(&doc, two), IRect::new(0, -144, 100, 80));
        assert_eq!(doc.fit_canvas_to_artboards(), (0, 144));
        assert_eq!((doc.width, doc.height), (100, 224));
        assert_eq!(board(&doc, two), IRect::new(0, 0, 100, 80));
        assert_eq!(board(&doc, one), IRect::new(0, 144, 100, 80));
        let copy = doc.siblings(Some(two))[0];
        let at = doc.layer(copy).map(Layer::pixel_bounds);
        assert_eq!(at, Some(IRect::new(10, 10, 1, 1)));
        // The next one on that side goes past it.
        let three = doc.artboard_beside(one, Side::Above, false);
        let three = three.map(|id| board(&doc, id).y);
        assert_eq!(three, Some(-144));
    }

    #[test]
    fn a_size_changes_round_the_layers_and_a_move_takes_them_along() {
        let mut doc = Document::empty(100, 80);
        let mut layer = Layer::raster(doc.allocate_id(), "Dot");
        layer.pixels.set8(10, 10, [255, 0, 0, 255]);
        let dot = doc.insert_top(layer);
        let id = doc.artboard_from_layers(&[dot]).unwrap_or(LayerId(0));
        let at = |doc: &Document| doc.layer(dot).map(|l| l.pixel_bounds().x);
        assert!(doc.set_artboard_rect(id, IRect::new(0, 0, 200, 80)));
        assert_eq!(at(&doc), Some(10));
        assert!(doc.set_artboard_rect(id, IRect::new(50, 0, 200, 80)));
        assert_eq!(at(&doc), Some(60));
    }
}
