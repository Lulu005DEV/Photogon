//! Making frames out of layers, and putting pictures into them.

use kurbo::Affine;

use super::tidy_names::made_up;
use super::{Document, FramePart, Layer, LayerId, LayerKind, PicFrame, SmartSpec};
use crate::text::FontLibrary;
use crate::vector::{path_of_shape, pen_of};

impl Document {
    /// Puts a picture into a frame, as large as it takes to fill it, in the
    /// place of what the frame showed. Gives back the new original.
    pub fn fill_frame(&mut self, id: LayerId, picture: &Document, name: &str) -> Option<u32> {
        self.layer(id)?.frame()?;
        self.settle_smart(id);
        let pixels = self.pixels_of(picture);
        let source = self.add_source(name, picture.width, picture.height, pixels);
        self.keep_layers_of(source, picture);
        self.show_in_frame(id, source);
        Some(source)
    }

    fn show_in_frame(&mut self, id: LayerId, source: u32) {
        self.name_frame(id, source);
        let Some(size) = self.source(source).map(super::Source::area) else {
            return;
        };
        let Some(spec) = self.smart_mut(id) else {
            return;
        };
        let Some(frame) = &spec.frame else {
            return;
        };
        let b = frame.frame_box();
        let (w, h) = (f64::from(size.w), f64::from(size.h));
        let scale = (b.width() / w).max(b.height() / h);
        let middle = b.center();
        // Whole pixels, so that a picture at its own size stays sharp.
        let (x, y) = (middle.x - w * scale / 2.0, middle.y - h * scale / 2.0);
        let place = Affine::new([scale, 0.0, 0.0, scale, x.round(), y.round()]);
        let mut new = SmartSpec::new(source, place.as_coeffs());
        new.frame = spec.frame.take();
        *spec = new;
        self.settle_frame(id);
        self.refresh_smart(id);
    }

    /// A frame is called after its picture, unless somebody named it.
    fn name_frame(&mut self, id: LayerId, source: u32) {
        let called = |name: &str| format!("{name} Frame");
        let old = self.source_of(id).map(|s| called(&s.name));
        let Some(new) = self.source(source).map(|s| called(&s.name)) else {
            return;
        };
        if let Some(layer) = self.layer_mut(id) {
            let name = &mut layer.props.name;
            if made_up(name) || old.as_ref() == Some(name) {
                *name = new;
            }
        }
    }

    /// Takes a layer off the list and shows it in a frame. False if it
    /// holds nothing to show.
    pub fn layer_into_frame(&mut self, layer: LayerId, frame: LayerId) -> bool {
        let framed = |l: &Layer| l.frame().is_some();
        if layer == frame || !self.layer(frame).is_some_and(framed) {
            return false;
        }
        if self.layer(layer).is_none_or(framed) || self.is_background(layer) {
            return false;
        }
        let Some(made) = self.convert_all_to_smart(&[layer]).or_else(|| {
            let smart = self.is_smart(layer);
            smart.then_some(layer)
        }) else {
            return false;
        };
        let Some(source) = self.source_of(made).map(|s| s.id) else {
            return false;
        };
        let filters = self.smart_mut(made).map(|s| std::mem::take(&mut s.filters));
        self.remove(made);
        self.show_in_frame(frame, source);
        if let Some(filters) = filters.filter(|f| !f.is_empty()) {
            self.edit_smart_filters(frame, |list| *list = filters);
        }
        self.active = Some(frame);
        true
    }

    /// Puts a frame round a layer that stays where it is, as a smart object.
    pub fn frame_layer(&mut self, layer: LayerId, frame: PicFrame) -> bool {
        if self.is_background(layer) || self.layer(layer).is_none_or(|l| l.frame().is_some()) {
            return false;
        }
        if !self.is_smart(layer) && self.convert_all_to_smart(&[layer]).is_none() {
            return false;
        }
        let id = self.active.filter(|&a| self.is_smart(a));
        let id = if self.is_smart(layer) {
            Some(layer)
        } else {
            id
        };
        let Some(id) = id else {
            return false;
        };
        self.settle_smart(id);
        if let Some(spec) = self.smart_mut(id) {
            spec.frame = Some(Box::new(frame));
        }
        self.refresh_smart(id);
        self.active = Some(id);
        true
    }

    /// Several layers as one smart object in a frame as large as they are.
    pub fn frame_from_layers(&mut self, ids: &[LayerId], name: &str) -> Option<LayerId> {
        let id = match ids {
            [one] if self.is_smart(*one) => *one,
            _ => self.convert_all_to_smart(ids)?,
        };
        let area = self.layer(id)?.pixel_bounds();
        if area.is_empty() || !self.frame_layer(id, PicFrame::rect(area)) {
            return None;
        }
        self.layer_mut(id)?.props.name = name.to_owned();
        Some(id)
    }

    /// Turns a shape or text layer into an empty frame of its outline.
    pub fn convert_to_frame(&mut self, id: LayerId, fonts: &mut FontLibrary) -> bool {
        if self.is_background(id) {
            return false;
        }
        let Some(layer) = self.layer(id) else {
            return false;
        };
        let offset = layer.props.offset;
        let outline = match &layer.props.kind {
            LayerKind::Shape(spec) => Some(path_of_shape(spec, offset, "Frame")),
            LayerKind::Text(spec) => {
                let mut path = pen_of("Frame", &fonts.outline_commands(spec));
                let (dx, dy) = (offset.0 as f32, offset.1 as f32);
                path.map(|p| [p[0] + dx, p[1] + dy]);
                Some(path)
            }
            _ => None,
        };
        let Some(outline) = outline.filter(|o| !o.is_empty()) else {
            return false;
        };
        let mut spec = SmartSpec::new(0, super::IDENTITY);
        spec.frame = Some(Box::new(PicFrame::of(outline)));
        let Some(layer) = self.layer_mut(id) else {
            return false;
        };
        layer.props.kind = LayerKind::Smart(Box::new(spec));
        layer.props.offset = (0, 0);
        self.refresh_smart(id);
        true
    }

    /// Takes the frame off a picture, which then shows in full, or the
    /// picture out of a frame.
    pub fn take_from_frame(&mut self, id: LayerId, part: FramePart) -> bool {
        let empty = self.is_empty_frame(id);
        self.edit_smart(id, |spec| match part {
            FramePart::Content => {
                let mut bare = SmartSpec::new(0, super::IDENTITY);
                bare.frame = spec.frame.take();
                *spec = bare;
            }
            _ if empty => {}
            _ => spec.frame = None,
        })
    }
}
