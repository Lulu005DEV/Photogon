//! Blocks whose layout other programs insist on, by their bytes.

#![allow(clippy::unwrap_used)]

use photogon_core::adjust::{Adjustment, LevelsChannel};
use photogon_core::io::psd;
use photogon_core::{Document, Layer, LayerKind};

fn block(a: &Adjustment, key: &[u8; 4]) -> Vec<u8> {
    let mut doc = Document::new(8, 8, Some([9, 9, 9, 255]));
    let kind = LayerKind::Adjustment(Box::new(a.clone()));
    let layer = Layer::new(doc.allocate_id(), "A", kind);
    doc.insert_top(layer);
    let bytes = psd::to_bytes(&doc).unwrap().0;
    let at = bytes.windows(4).position(|w| w == key).unwrap();
    let long = u32::from_be_bytes(bytes[at + 4..at + 8].try_into().unwrap());
    bytes[at + 8..at + 8 + long as usize].to_vec()
}

/// Without the mark ag-psd refuses the whole file, and so may others.
#[test]
fn levels_have_the_mark_after_twenty_nine_channels() {
    let mut set = <[LevelsChannel; 5]>::default();
    (set[0].black, set[0].white, set[0].gamma) = (15, 230, 1.3);
    let data = block(&Adjustment::Levels(set), b"levl");
    assert_eq!(data.len(), 632);
    assert_eq!(data[..12], [0, 2, 0, 15, 0, 230, 0, 0, 0, 255, 0, 130]);
    assert_eq!(data[292..300], *b"Lvls\x00\x03\x00\x3e");
}

#[test]
fn the_hue_of_colorize_is_written_as_photoshop_has_it() {
    for (hue, wanted) in [(200, -160i16), (180, 180), (181, -179), (0, 0), (40, 40)] {
        let a = Adjustment::HueSaturation {
            hue,
            saturation: 0,
            lightness: 0,
            colorize: true,
            ranges: None,
            limits: None,
        };
        let data = block(&a, b"hue2");
        assert_eq!(i16::from_be_bytes([data[4], data[5]]), wanted, "{hue}");
    }
}
