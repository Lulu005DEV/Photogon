//! Moving the selected pixels of a layer, as the Move tool does with a
//! selection. The pixels float: what they covered is remembered, so moving
//! them again brings it back, until something else changes the layer.

use super::{bounds, pixels};
use crate::blend::BlendMode;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::paint::can_paint;
use crate::space::{Cmyk, Space};
use crate::tile::{InkPx, Pixels, Plane};

/// Selected pixels lifted off a layer.
#[derive(Clone)]
pub struct Floating {
    pub layer: LayerId,
    /// The layer as it was.
    whole: Pixels,
    /// The layer without the lifted pixels (all of it, for a copy).
    under: Pixels,
    /// Where the lifted pixels came from, in canvas coordinates.
    rect: IRect,
    /// With all their numbers.
    lifted: Vec<InkPx>,
    /// The selection when lifted: its bounds and its values there.
    area: IRect,
    shape: Vec<u8>,
    /// How far the pixels have been moved so far.
    pub offset: (i32, i32),
}

impl Floating {
    /// Lifts the selected pixels of layer `id`. `copy` leaves the originals in
    /// place (Alt-drag). `None` without a selection or a paintable layer.
    pub fn lift(doc: &Document, id: LayerId, copy: bool) -> Option<Self> {
        let area = bounds(doc)?;
        if !can_paint(doc, id) {
            return None;
        }
        let layer = doc.layer(id)?;
        let rect = area.intersect(layer.pixel_bounds());
        let lifted = pixels::taken(doc, id, rect);
        let under = if copy {
            layer.pixels.clone()
        } else {
            let mut cut = doc.clone();
            pixels::clear(&mut cut, id);
            cut.layer(id)?.pixels.clone()
        };
        let shape = doc.selection.as_ref()?.read_rect(area);
        Some(Self {
            layer: id,
            whole: layer.pixels.clone(),
            under,
            rect,
            lifted,
            area,
            shape,
            offset: (0, 0),
        })
    }

    /// `base` with the pixels dropped `by` further than they have moved so
    /// far, and the selection with them. Starts from what was under the
    /// pixels, so it can be called again at every step of a drag.
    pub fn placed(&self, base: &Document, by: (i32, i32)) -> Option<Document> {
        let (dx, dy) = (self.offset.0 + by.0, self.offset.1 + by.1);
        let mut doc = base.clone();
        let layer = doc.layer_mut(self.layer)?;
        let home = (dx, dy) == (0, 0);
        layer.pixels = if home { &self.whole } else { &self.under }.clone();
        if !self.rect.is_empty() && !home {
            let target = self.rect.translate(dx, dy);
            let mut below = layer.read_whole(target);
            let locked = layer.locks().transparency;
            for (under, above) in below.iter_mut().zip(&self.lifted) {
                let mut mixed = Cmyk::over(*under, *above, BlendMode::Normal, 1.0);
                if locked && under[3] <= 0.0 {
                    continue;
                }
                if locked {
                    mixed[3] = under[3];
                }
                *under = mixed;
            }
            layer.write_whole(target, &below);
        }
        let area = self.area.translate(dx, dy);
        doc.selection = Some(Plane::from_rect(area, &self.shape, 0));
        Some(doc)
    }

    /// The same pixels, counted as moved `by` further.
    pub fn moved(mut self, by: (i32, i32)) -> Self {
        self.offset = (self.offset.0 + by.0, self.offset.1 + by.1);
        self
    }
}

/// `base` with the selected pixels of layer `id` moved by (`dx`, `dy`) and the
/// selection moved with them. `copy` leaves the originals in place (Alt-drag).
/// Returns `None` if there is no selection or the layer cannot be painted on.
pub fn move_selected(
    base: &Document,
    id: LayerId,
    dx: i32,
    dy: i32,
    copy: bool,
) -> Option<Document> {
    Floating::lift(base, id, copy)?.placed(base, (dx, dy))
}

#[cfg(test)]
mod tests {
    use super::Floating;
    use crate::doc::Document;
    use crate::geom::IRect;
    use crate::select::{SelectOp, apply, rectangle};

    #[test]
    fn moving_back_restores_what_the_pixels_covered() {
        let mut doc = Document::new(600, 400, Some([255, 255, 255, 255]));
        let id = doc.active.unwrap();
        doc.layer_mut(id)
            .unwrap()
            .write_canvas8(IRect::new(300, 0, 10, 10), &[[255, 0, 0, 255]; 100]);
        let canvas = doc.canvas();
        apply(
            &mut doc,
            rectangle(IRect::new(300, 0, 10, 10), canvas),
            SelectOp::Replace,
            0.0,
        );
        let float = Floating::lift(&doc, id, false).unwrap();
        // Over white pixels, then back again in a second move.
        let first = float.placed(&doc, (-100, 0)).unwrap();
        let float = float.moved((-100, 0));
        assert_eq!(first.layer(id).unwrap().pixel8(205, 5), [255, 0, 0, 255]);
        let back = float.placed(&first, (100, 0)).unwrap();
        let layer = back.layer(id).unwrap();
        assert_eq!(layer.pixel8(205, 5), [255, 255, 255, 255]);
        assert_eq!(layer.pixel8(305, 5), [255, 0, 0, 255]);
        assert_eq!(
            crate::select::bounds(&back),
            Some(IRect::new(300, 0, 10, 10))
        );
    }
}
