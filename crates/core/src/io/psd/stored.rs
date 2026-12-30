//! The flattened picture a PSD carries beside its layers: how the program that
//! wrote the file drew it. Photogon's own drawing is measured against it.

use super::raw::color::Reading;
use super::raw::{self, Cursor, picture};
use crate::tile::Pixels;

/// The resource that names the writer of a file.
const VERSION: u16 = 1057;

/// What a file says about its flattened picture, and the picture.
pub struct Stored {
    /// The program that wrote the file, as "Adobe Photoshop 2026".
    pub writer: String,
    /// The writer drew the picture; without this it is only a white sheet.
    pub real: bool,
    /// The file has layers, so there is something to draw it from.
    pub layered: bool,
    /// Laid over white: where a pixel is see-through its color is mixed with
    /// white already.
    pub over_white: bool,
    /// The picture, as a document opened from the file keeps its layers.
    /// Empty when it cannot be read.
    pub pixels: Option<Pixels>,
}

/// The flattened picture of a PSD or PSB file. `None` if it is not one.
pub fn stored(bytes: &[u8]) -> Option<Stored> {
    let raw = raw::parse(bytes)?;
    let (real, writer) = raw.resource(VERSION).and_then(about).unwrap_or_default();
    let mut pixels = Pixels::new(picture::store(&raw));
    let single = raw.mode != raw::MULTICHANNEL;
    let read = single && picture::flat(&raw, &Reading::of(&raw), &mut pixels);
    Some(Stored {
        writer,
        real,
        layered: !raw.layers.is_empty(),
        over_white: raw.clear,
        pixels: read.then_some(pixels),
    })
}

/// Whether the picture is real, and the version of the program.
fn about(data: &[u8]) -> Option<(bool, String)> {
    let real = *data.get(4)? != 0;
    let mut c = Cursor::new(data.get(5..)?);
    let _name = c.unicode()?;
    Some((real, c.unicode()?))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::doc::{Document, Layer};
    use crate::geom::IRect;

    #[test]
    fn a_written_file_gives_its_flattened_picture_back() {
        let mut doc = Document::new(40, 30, Some([200, 100, 50, 255]));
        let mut dot = Layer::raster(doc.allocate_id(), "Dot");
        let rect = IRect::new(5, 5, 10, 10);
        dot.pixels.write_rect(rect, &[[0.0, 1.0, 0.0, 1.0]; 100]);
        doc.insert_top(dot);
        let bytes = super::super::to_bytes(&doc).unwrap().0;
        let out = stored(&bytes).unwrap();
        assert!(out.real && out.layered);
        assert!(out.writer.contains("Photogon"), "{}", out.writer);
        let pixels = out.pixels.unwrap();
        assert_eq!(pixels.get(7, 7), [0.0, 1.0, 0.0, 1.0]);
        assert_eq!((pixels.get(30, 20)[0] * 255.0).round(), 200.0);
    }

    #[test]
    fn what_is_no_psd_has_no_picture() {
        assert!(stored(b"GIF89a").is_none());
    }
}
