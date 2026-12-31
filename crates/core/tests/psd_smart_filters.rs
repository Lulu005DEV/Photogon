//! Smart filters in a PSD, as Photoshop writes and wants them.

#![allow(clippy::unwrap_used)]

use photogon_core::adjust::{Adjustment, LevelsChannel};
use photogon_core::composite::flatten;
use photogon_core::doc::SmartWork;
use photogon_core::filter::Filter;
use photogon_core::io::psd;
use photogon_core::{Document, IRect, Layer, LayerId, LayerKind, Plane};

const SIZE: (u32, u32) = (640, 480);

/// A blurred red square whose left half is kept sharp by the filter mask.
fn blurred() -> (Document, LayerId) {
    let mut doc = Document::new(SIZE.0, SIZE.1, Some([255; 4]));
    let mut layer = Layer::raster(doc.allocate_id(), "Square");
    let rect = IRect::new(200, 100, 240, 240);
    let red = vec![[0.8, 0.1, 0.1, 1.0]; rect.area()];
    layer.pixels.write_rect(rect, &red);
    let id = doc.insert_top(layer);
    assert!(doc.convert_to_smart(id));
    doc.add_smart_filter(id, Filter::GaussianBlur { radius: 12.0 });
    let mut mask = Plane::new(255);
    let half = IRect::new(0, 0, 320, 480);
    mask.write_rect(half, &vec![0; half.area()]);
    doc.edit_smart(id, |s| s.filter_mask.plane = Some(mask));
    (doc, id)
}

fn smart(doc: &Document) -> LayerId {
    let mut all = doc.layers();
    let found = all.find(|l| matches!(l.props.kind, LayerKind::Smart(_)));
    found.map(|l| l.id).unwrap()
}

#[test]
fn a_filter_mask_comes_back_and_works() {
    let (doc, id) = blurred();
    let bytes = psd::to_bytes(&doc).unwrap().0;
    let mut back = psd::from_bytes(&bytes).unwrap().doc;
    let place = smart(&back);
    let mask = back.layer(place).unwrap().filter_mask().unwrap();
    let offset = back.layer(place).unwrap().props.offset;
    let at = |x: i32| mask.get(x - offset.0, 220 - offset.1);
    assert_eq!((at(100), at(319), at(321), at(600)), (0, 0, 255, 255));
    // From its settings alone it looks as it did here.
    back.refresh_smart(place);
    let (a, b) = (flatten(&doc), flatten(&back));
    let far = a.iter().flatten().zip(b.iter().flatten());
    let far = far.map(|(x, y)| x.abs_diff(*y)).max().unwrap();
    assert!(far <= 1, "{far}");
    assert!(doc.layer(id).is_some());
}

/// Photoshop has four bytes for the length of each packed row of this block,
/// though everywhere else in a PSD it has two.
#[test]
fn rows_of_the_mask_have_their_lengths_in_four_bytes() {
    let (doc, _) = blurred();
    let bytes = psd::to_bytes(&doc).unwrap().0;
    let block = bytes.windows(4).rposition(|w| w == b"FEid").unwrap();
    let canvas = [0, 0, SIZE.1, SIZE.0].map(u32::to_be_bytes).concat();
    let inside = &bytes[block..];
    let mask = inside.windows(16).rposition(|w| w == canvas).unwrap();
    let sheet = &inside[mask + 16..];
    let held = u64::from_be_bytes(sheet[..8].try_into().unwrap()) as usize;
    let sheet = &sheet[8..8 + held];
    assert_eq!(sheet[..2], [0, 1], "packed");
    let table = SIZE.1 as usize * 4;
    let lengths = sheet[2..2 + table].as_chunks::<4>().0;
    let packed: u32 = lengths.iter().map(|b| u32::from_be_bytes(*b)).sum();
    assert_eq!(2 + table + packed as usize, held);
}

/// Photoshop keeps the filtered pixels whole in the layer and hides them with
/// the mask when it draws, so that is what goes into the file and comes out.
#[test]
fn the_layer_is_saved_with_its_filter_everywhere() {
    for by in [(0, 0), (34, -19)] {
        let (mut doc, id) = blurred();
        doc.translate_layer(id, by.0, by.1);
        let bytes = psd::to_bytes(&doc).unwrap().0;
        // Without the block of the mask, the layer shows the blur everywhere.
        let key = bytes.windows(4).position(|w| w == b"FEid").unwrap();
        let mut whole = bytes.clone();
        whole[key..key + 4].copy_from_slice(b"FXxx");
        let whole = psd::from_bytes(&whole).unwrap().doc;
        let left = |d: &Document| {
            let at = (220 + by.1) * SIZE.0 as i32 + 190 + by.0;
            flatten(d)[at as usize]
        };
        assert!(left(&doc) == [255; 4] && left(&whole)[1] < 250, "{by:?}");
        // With it, the picture is the same as before it was saved.
        let back = psd::from_bytes(&bytes).unwrap().doc;
        let (a, b) = (flatten(&doc), flatten(&back));
        let far = a.iter().flatten().zip(b.iter().flatten());
        let far = far.map(|(x, y)| x.abs_diff(*y)).max().unwrap();
        assert!(far <= 1, "{by:?} {far}");
    }
}

/// Levels and Curves hold settings for a black that only CMYK pictures have.
#[test]
fn levels_and_curves_on_a_smart_object_can_be_saved() {
    let some = LevelsChannel {
        black: 20,
        white: 230,
        gamma: 1.4,
        ..LevelsChannel::default()
    };
    let line = || vec![(0, 0), (255, 255)];
    for black in [false, true] {
        let mut levels = [LevelsChannel::default(); 5];
        let mut curves = [line(), line(), line(), line(), line()];
        for i in [0, 2].into_iter().chain(black.then_some(4)) {
            levels[i] = some;
            curves[i] = vec![(0, 10), (100, 140), (255, 250)];
        }
        for work in [Adjustment::Levels(levels), Adjustment::Curves(curves)] {
            let (mut doc, id) = blurred();
            assert!(doc.add_smart_filter(id, work.clone()));
            let (bytes, notes) = psd::to_bytes(&doc).unwrap();
            assert!(notes.is_empty(), "{notes:?}");
            let back = psd::from_bytes(&bytes).unwrap().doc;
            let layer = back.layer(smart(&back)).unwrap();
            let LayerKind::Smart(spec) = &layer.props.kind else {
                panic!("not smart");
            };
            let kept = SmartWork::from(work.clone());
            assert!(spec.filters.iter().any(|f| f.work == kept), "{work:?}");
        }
    }
}
