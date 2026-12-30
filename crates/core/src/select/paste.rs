//! Copy Merged and placing pasted pixels: in the middle of an area, or into
//! (or outside) the selection through a layer mask.

use super::bounds;
use super::pixels::{Clip, paste};
use crate::composite::render_whole;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::paint::selection_weights;
use crate::tile::Plane;

/// The selected part of all visible layers together, or the whole canvas
/// without a selection. `None` if nothing there has any pixels.
pub fn copy_merged(doc: &Document) -> Option<Clip> {
    let canvas = doc.canvas();
    let rect = bounds(doc).map_or(canvas, |r| r.intersect(canvas));
    if rect.is_empty() {
        return None;
    }
    let mut data = render_whole(doc, rect);
    for (p, w) in data.iter_mut().zip(selection_weights(doc, rect)) {
        p[3] *= f32::from(w) / 255.0;
    }
    data.iter()
        .any(|p| p[3] > 0.0)
        .then(|| Clip::of(doc, rect, data))
}

/// The clip moved so that its middle sits on the middle of `around`.
pub fn centred(clip: &Clip, around: IRect) -> Clip {
    let x = around.x + (around.w - clip.rect.w) / 2;
    let y = around.y + (around.h - clip.rect.h) / 2;
    clip.at(IRect::new(x, y, clip.rect.w, clip.rect.h))
}

/// Paste Into (or, with `outside`, Paste Outside): the clip centred on the
/// selection, on a new layer whose mask is the selection (or everything but
/// it). The mask is unlinked, so moving the layer moves the pixels inside it.
/// The selection is dropped. `None` without a selection.
pub fn paste_masked(doc: &mut Document, clip: &Clip, name: &str, outside: bool) -> Option<LayerId> {
    let area = bounds(doc)?;
    let selection = doc.selection.take()?;
    let mask = if outside {
        let canvas = doc.canvas();
        let inverse: Vec<u8> = selection
            .read_rect(canvas)
            .iter()
            .map(|v| 255 - v)
            .collect();
        let mut mask = Plane::new(255);
        mask.write_rect(canvas, &inverse);
        mask
    } else {
        selection
    };
    let id = paste(doc, &centred(clip, area), name);
    if let Some(layer) = doc.layer_mut(id) {
        layer.mask = Some(mask);
        layer.props.mask_unlinked = true;
    }
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::{centred, copy_merged, paste_masked};
    use crate::doc::{Document, Layer};
    use crate::geom::IRect;
    use crate::select::pixels::Clip;
    use crate::select::{SelectOp, apply, rectangle};
    use crate::tile::Pixels;

    fn clip(rect: IRect) -> Clip {
        Clip::new(rect, vec![[1.0, 0.0, 0.0, 1.0]; rect.area()])
    }

    #[test]
    fn centred_puts_the_middle_on_the_middle() {
        let moved = centred(
            &clip(IRect::new(450, 120, 200, 200)),
            IRect::new(0, 0, 400, 300),
        );
        assert_eq!(moved.rect, IRect::new(100, 50, 200, 200));
    }

    #[test]
    fn copy_merged_takes_every_visible_layer() {
        let mut doc = Document::new(600, 400, Some([255, 255, 255, 255]));
        let mut top = Layer::raster(doc.allocate_id(), "Top");
        top.pixels = Pixels::from_rect(
            doc.depth,
            IRect::new(0, 0, 10, 10),
            &clip(IRect::new(0, 0, 10, 10)).data,
        );
        doc.insert_above_active(top);
        let canvas = doc.canvas();
        apply(
            &mut doc,
            rectangle(IRect::new(5, 0, 10, 1), canvas),
            SelectOp::Replace,
            0.0,
        );
        let merged = copy_merged(&doc).unwrap_or_else(|| panic!("nothing copied"));
        assert_eq!(merged.rect, IRect::new(5, 0, 10, 1));
        // Red from the top layer, then white from the one below.
        assert_eq!(merged.data[0], [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(merged.data[9], [1.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn paste_into_masks_the_new_layer_with_the_selection() {
        let mut doc = Document::new(600, 400, None);
        let canvas = doc.canvas();
        let area = IRect::new(300, 200, 100, 100);
        apply(&mut doc, rectangle(area, canvas), SelectOp::Replace, 0.0);
        let id = paste_masked(&mut doc, &clip(IRect::new(0, 0, 50, 50)), "Layer", false);
        let layer = id
            .and_then(|id| doc.layer(id))
            .unwrap_or_else(|| panic!("no layer"));
        assert_eq!(layer.pixel_bounds(), IRect::new(325, 225, 50, 50));
        let mask = layer.mask.as_ref().unwrap_or_else(|| panic!("no mask"));
        assert_eq!((mask.get(350, 250), mask.get(10, 10)), (255, 0));
        assert!(layer.props.mask_unlinked && doc.selection.is_none());
        let id = {
            apply(&mut doc, rectangle(area, canvas), SelectOp::Replace, 0.0);
            paste_masked(&mut doc, &clip(IRect::new(0, 0, 50, 50)), "Layer", true)
        };
        let mask = id
            .and_then(|id| doc.layer(id)?.mask.clone())
            .unwrap_or_else(|| panic!("no mask"));
        assert_eq!((mask.get(350, 250), mask.get(10, 10)), (0, 255));
    }
}
