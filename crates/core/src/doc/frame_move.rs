//! Moving and resizing the parts of a frame.

use std::sync::Arc;

use super::frame::Inside;
use super::{Document, FramePart, Layer, LayerId, LayerKind, PicFrame, SmartSpec};
use crate::geom::IRect;
use crate::tile::Pixels;
use crate::transform::Deform;

impl Document {
    /// The outline of a frame, for changes.
    fn frame_mut(&mut self, id: LayerId) -> Option<&mut PicFrame> {
        self.smart_mut(id)?.frame.as_deref_mut()
    }

    /// Whether a layer is a frame that shows nothing yet.
    pub fn is_empty_frame(&self, id: LayerId) -> bool {
        self.layer(id).is_some_and(|l| l.frame().is_some()) && self.source_of(id).is_none()
    }

    /// Adds an empty frame above the active layer.
    pub fn new_frame_layer(&mut self, frame: PicFrame, name: &str) -> LayerId {
        let mut spec = SmartSpec::new(0, super::IDENTITY);
        spec.frame = Some(Box::new(frame));
        let kind = LayerKind::Smart(Box::new(spec));
        let layer = Layer::new(self.allocate_id(), name, kind);
        self.insert_above_active(layer)
    }

    /// Draws a frame again from the picture that is being dragged about.
    fn redraw_framed(&mut self, id: LayerId) {
        let shown = self.layer(id).and_then(|l| {
            let frame = l.frame()?;
            let (whole, by) = frame.inside.as_ref()?;
            Some(frame.cut(whole, *by))
        });
        match (shown, self.layer_mut(id)) {
            (Some(pixels), Some(layer)) => layer.pixels = pixels,
            _ => self.refresh_smart(id),
        }
    }

    /// Moves the outline or the picture of a frame alone. Call
    /// [`Self::settle_frame`] once it lies where it should.
    pub fn move_frame_part(&mut self, id: LayerId, part: FramePart, dx: i32, dy: i32) {
        self.settle_smart(id);
        let whole = match self.layer(id).and_then(Layer::frame) {
            None => return,
            Some(f) => f.inside.clone(),
        };
        let (whole, (x, y)) = whole.unwrap_or_else(|| self.whole_picture(id));
        let Some(spec) = self.smart_mut(id) else {
            return;
        };
        if part == FramePart::Content {
            spec.transform[4] += f64::from(dx);
            spec.transform[5] += f64::from(dy);
            if let Some(mask) = &mut spec.filter_mask.plane {
                *mask = crate::transform::shift_plane(mask, dx, dy);
            }
        }
        if let Some(frame) = &mut spec.frame {
            frame.inside = Some(if part == FramePart::Content {
                (whole, (x + dx, y + dy))
            } else {
                frame.shift(dx, dy);
                (whole, (x, y))
            });
        }
        self.redraw_framed(id);
    }

    /// Changes the outline of a frame alone.
    pub fn map_frame(&mut self, id: LayerId, map: &Deform) -> bool {
        self.settle_smart(id);
        let whole = match self.layer(id).and_then(Layer::frame) {
            None => return false,
            Some(f) => f.inside.clone(),
        };
        let whole = whole.unwrap_or_else(|| self.whole_picture(id));
        if let Some(frame) = self.frame_mut(id) {
            frame.map(map);
            frame.inside = Some(whole);
        }
        self.redraw_framed(id);
        true
    }

    /// The box on the canvas of one part of a frame, or of both.
    pub fn part_box(&self, id: LayerId, part: FramePart) -> Option<IRect> {
        let layer = self.layer(id)?;
        layer.frame()?;
        if part != FramePart::Content {
            return Some(layer.own_box());
        }
        let LayerKind::Smart(spec) = &layer.props.kind else {
            return None;
        };
        let size = self.source(spec.source)?.area();
        let (dx, dy) = layer.props.offset;
        let area = match spec.deform(size)? {
            Deform::Affine(a) => crate::transform::mapped_rect(size, a),
            Deform::Mesh(m) => m.dest_rect(),
        };
        Some(area.translate(dx, dy))
    }

    /// Puts one part of a frame through `map`, from canvas to canvas.
    pub fn map_frame_part(&mut self, id: LayerId, part: FramePart, map: kurbo::Affine) -> bool {
        if part != FramePart::Content {
            let done = self.map_frame(id, &Deform::Affine(map));
            self.settle_frame(id);
            return done;
        }
        match self.smart_place(id) {
            Some((place, bend)) => {
                self.put_smart(id, (map * place).as_coeffs(), bend, FramePart::Content)
            }
            None => false,
        }
    }

    /// Lets go of what was kept for a drag.
    pub fn settle_frame(&mut self, id: LayerId) {
        if let Some(frame) = self.frame_mut(id) {
            frame.inside = None;
        }
    }

    /// The picture of a frame as if it had no outline.
    fn whole_picture(&mut self, id: LayerId) -> Inside {
        let empty = Pixels::new(self.store());
        let Some(frame) = self.smart_mut(id).and_then(|s| s.frame.take()) else {
            return (Arc::new(empty), (0, 0));
        };
        self.refresh_smart(id);
        let whole = self.layer(id).map(|l| l.pixels.clone());
        if let Some(spec) = self.smart_mut(id) {
            spec.frame = Some(frame);
        }
        (Arc::new(whole.unwrap_or(empty)), (0, 0))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Document, FramePart, Layer, LayerId, PicFrame};
    use crate::geom::IRect;
    use crate::tile::Pixels;

    /// A frame at 10, 10 of 20 x 20 with a 40 x 20 picture in it.
    fn framed() -> (Document, LayerId) {
        let mut doc = Document::empty(100, 100);
        let id = doc.new_frame_layer(PicFrame::rect(IRect::new(10, 10, 20, 20)), "Frame");
        let mut picture = Document::empty(40, 20);
        let mut layer = Layer::raster(picture.allocate_id(), "Picture");
        for (x, y) in (0..40).flat_map(|x| (0..20).map(move |y| (x, y))) {
            layer.pixels.set8(x, y, [x as u8, y as u8, 200, 255]);
        }
        picture.insert_top(layer);
        assert!(doc.is_empty_frame(id));
        assert!(doc.fill_frame(id, &picture, "Picture").is_some());
        (doc, id)
    }

    fn at(doc: &Document, id: LayerId, x: i32, y: i32) -> [u8; 4] {
        doc.layer(id).map_or([0; 4], |l| l.pixels.get8(x, y))
    }

    #[test]
    fn a_picture_fills_the_frame_and_is_cut_by_it() {
        let (doc, id) = framed();
        let bounds = doc.layer(id).map(Layer::pixel_bounds);
        assert_eq!(bounds, Some(IRect::new(10, 10, 20, 20)));
        // The middle half of the picture shows.
        assert_eq!(at(&doc, id, 10, 10), [10, 0, 200, 255]);
        assert_eq!(at(&doc, id, 29, 29), [29, 19, 200, 255]);
    }

    #[test]
    fn the_parts_move_on_their_own_and_together() {
        let (mut doc, id) = framed();
        doc.move_frame_part(id, FramePart::Content, 5, 0);
        doc.move_frame_part(id, FramePart::Content, 5, 0);
        assert_eq!(at(&doc, id, 10, 10), [0, 0, 200, 255]);
        doc.settle_frame(id);
        let dragged = doc.layer(id).map(|l| l.pixels.clone());
        doc.refresh_smart(id);
        let fresh = doc.layer(id).map(|l| l.pixels.clone());
        let all = IRect::new(0, 0, 100, 100);
        assert_eq!(
            dragged.map(|p| p.read_rect(all)),
            fresh.map(|p| p.read_rect(all)),
            "the same as drawn from the original"
        );
        doc.move_frame_part(id, FramePart::Frame, 10, 0);
        assert_eq!(at(&doc, id, 20, 10), [10, 0, 200, 255]);
        assert_eq!(at(&doc, id, 10, 10), [0; 4]);
    }

    #[test]
    fn an_ellipse_leaves_its_corners_out() {
        let frame = PicFrame::ellipse(IRect::new(0, 0, 40, 40));
        assert_eq!(frame.bounds(), IRect::new(0, 0, 40, 40));
        let mut whole = Pixels::new(crate::depth::Depth::Eight);
        let all = IRect::new(0, 0, 40, 40);
        whole.write_rect(all, &vec![[1.0; 4]; 1600]);
        let cut = frame.cut(&whole, (0, 0));
        assert_eq!(cut.get8(1, 1), [0; 4]);
        assert_eq!(cut.get8(20, 20), [255; 4]);
    }
}
