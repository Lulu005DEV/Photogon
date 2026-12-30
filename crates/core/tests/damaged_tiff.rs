//! Damaged TIFF files give an error or a picture and nothing else.

#![allow(clippy::unwrap_used)]

use photogon_core::io::{self, SaveKind, SaveTarget, save_target};
use photogon_core::{Document, Layer};

/// The tags of a layered TIFF say how long the layers are. A damaged length
/// once closed the program.
#[test]
fn damaged_lengths_in_a_layered_tiff_do_no_harm() {
    let path = std::env::temp_dir().join(format!("photogon-damaged-{}.tif", std::process::id()));
    let mut doc = Document::new(64, 48, Some([255; 4]));
    let layer = Layer::raster(doc.allocate_id(), "Second");
    doc.insert_top(layer);
    let mut target = SaveTarget::new(SaveKind::Tiff);
    target.options.tiff_layers = true;
    save_target(&doc, &path, &target).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    // Which end of a number comes first is said at the start.
    let big = bytes[0] == b'M';
    let long = |b: [u8; 4]| {
        if big {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        }
    };
    let short = |b: [u8; 2]| {
        if big {
            u16::from_be_bytes(b)
        } else {
            u16::from_le_bytes(b)
        }
    };
    let start = long(bytes[4..8].try_into().unwrap()) as usize;
    let count = short(bytes[start..start + 2].try_into().unwrap());
    assert!(count > 8, "an ordinary list of tags");
    for tag in 0..usize::from(count) {
        for length in [u32::MAX, 0x7fff_ffff, 0x0fff_fff0] {
            let mut damaged = bytes.clone();
            let at = start + 2 + tag * 12 + 4;
            let length = if big {
                length.to_be_bytes()
            } else {
                length.to_le_bytes()
            };
            damaged[at..at + 4].copy_from_slice(&length);
            std::fs::write(&path, damaged).unwrap();
            // An error or a picture, but an answer.
            drop(io::open(&path));
        }
    }
    drop(std::fs::remove_file(&path));
}
