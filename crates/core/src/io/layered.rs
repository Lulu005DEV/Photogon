//! Several pictures in one document, a layer each: the frames of a GIF, the
//! pages of a TIFF or of a PDF.

use super::decode::{fill, quad};
use crate::color::to_f32;
use crate::depth::{Depth, Px};
use crate::doc::{Document, Layer, LayerId};

/// Interleaved red, green, blue and alpha samples, straight alpha.
#[derive(Debug)]
pub enum Samples {
    Eight(Vec<u8>),
    Sixteen(Vec<u16>),
}

/// One picture on its way to becoming a layer.
#[derive(Debug)]
pub struct Picture {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub samples: Samples,
    /// Where the top left corner goes in the document.
    pub at: (i32, i32),
    /// How long a frame stays, for pictures that are frames. Zero otherwise.
    pub delay_ms: u32,
}

/// The document and the layers made from the pictures, bottom first.
pub struct Stack {
    pub doc: Document,
    pub ids: Vec<LayerId>,
}

/// One layer for each picture, the first at the bottom. Only the first layer
/// is shown, because the pictures lie on top of each other.
///
/// The document is large enough for every picture. Returns `None` when there
/// are no pictures.
pub fn stack(pictures: Vec<Picture>, depth: Depth) -> Option<Stack> {
    let (w, h) = pictures.iter().fold((1, 1), |(w, h), p| {
        (
            w.max(p.width.saturating_add_signed(p.at.0)),
            h.max(p.height.saturating_add_signed(p.at.1)),
        )
    });
    if pictures.is_empty() {
        return None;
    }
    let mut doc = Document::empty(w, h);
    doc.depth = depth;
    let ids = append(&mut doc, pictures, true);
    // The first picture is the one to look at.
    doc.active = ids.first().copied();
    Some(Stack { doc, ids })
}

/// Adds a layer on top for each picture, at the document's depth. The first is
/// shown when `show_first` is set; the others are hidden.
pub fn append(doc: &mut Document, pictures: Vec<Picture>, show_first: bool) -> Vec<LayerId> {
    let depth = doc.depth;
    let mut ids = Vec::with_capacity(pictures.len());
    for (n, picture) in pictures.into_iter().enumerate() {
        let mut layer = Layer::raster(doc.allocate_id(), picture.name);
        layer.props.offset = picture.at;
        layer.props.visible = show_first && n == 0;
        let (pw, ph) = (picture.width, picture.height);
        match &picture.samples {
            Samples::Eight(raw) => fill(&mut layer.pixels, depth, pw, ph, |i| to_f32(quad(raw, i))),
            Samples::Sixteen(raw) => fill(&mut layer.pixels, depth, pw, ph, |i| -> Px {
                quad(raw, i).map(|v| f32::from(v) / 65535.0)
            }),
        }
        ids.push(doc.insert_top(layer));
    }
    ids
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn picture(name: &str, w: u32, h: u32, value: u8) -> Picture {
        Picture {
            name: name.into(),
            width: w,
            height: h,
            samples: Samples::Eight(vec![value; (w * h * 4) as usize]),
            at: (0, 0),
            delay_ms: 0,
        }
    }

    #[test]
    fn one_layer_each_first_at_the_bottom_and_shown() {
        let s = stack(
            vec![picture("a", 4, 3, 10), picture("b", 6, 2, 20)],
            Depth::Eight,
        )
        .unwrap();
        assert_eq!((s.doc.width, s.doc.height), (6, 3));
        assert_eq!(s.doc.root(), &s.ids[..]);
        let visible: Vec<bool> = s
            .ids
            .iter()
            .map(|i| s.doc.layer(*i).unwrap().props.visible)
            .collect();
        assert_eq!(visible, [true, false]);
        assert_eq!(s.doc.active, Some(s.ids[0]));
    }

    #[test]
    fn no_pictures_make_no_document() {
        assert!(stack(Vec::new(), Depth::Eight).is_none());
    }

    #[test]
    fn sixteen_bit_samples_keep_their_value() {
        let p = Picture {
            samples: Samples::Sixteen(vec![65535, 0, 0, 65535]),
            width: 1,
            height: 1,
            ..picture("x", 1, 1, 0)
        };
        let s = stack(vec![p], Depth::Sixteen).unwrap();
        let layer = s.doc.layer(s.ids[0]).unwrap();
        assert_eq!(layer.pixels.get(0, 0), [1.0, 0.0, 0.0, 1.0]);
    }
}
