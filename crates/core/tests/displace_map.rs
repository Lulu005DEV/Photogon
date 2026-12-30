//! 0.3 Phase 18.8: Displace with a picture as its map.

#![allow(clippy::unwrap_used)]

use photogon_core::doc::SmartWork;
use photogon_core::filter::window::*;
use photogon_core::{Document, LayerId, Rgba8};

const W: i32 = 240;
const H: i32 = 160;

fn picture(f: impl Fn(i32, i32) -> Rgba8) -> (Document, LayerId) {
    let mut doc = Document::new(W as u32, H as u32, Some([255; 4]));
    let px: Vec<Rgba8> = (0..W * H).map(|i| f(i % W, i / W)).collect();
    let canvas = doc.canvas();
    let id = doc.active.unwrap();
    doc.layer_mut(id).unwrap().write_canvas8(canvas, &px);
    (doc, id)
}

fn after(doc: &Document, id: LayerId, work: &Large) -> Vec<Rgba8> {
    let mut doc = doc.clone();
    assert!(doc.apply_work(id, &SmartWork::from(work.clone())));
    let canvas = doc.canvas();
    doc.layer(id).unwrap().read_canvas8(canvas)
}

#[test]
fn a_map_moves_pixels_by_its_first_two_channels() {
    let (doc, id) = picture(|x, y| [x as u8, y as u8, 0, 255]);
    let map = |r: u8, g: u8| Sheet::new(2, 1, 2, vec![r, g, r, g]).unwrap();
    let mut work = Displace {
        across: 50.0,
        down: 100.0,
        stretch: true,
        wrap: false,
        map: map(168, 108),
    };
    let px = after(&doc, id, &Large::Displace(work.clone()));
    // 40 * 50 % to the side, -20 * 100 % up.
    assert_eq!(px[(80 * W + 100) as usize], [120, 60, 0, 255]);
    assert_eq!(
        px[(5 * W + 230) as usize],
        [239, 0, 0, 255],
        "the edge goes on"
    );
    work.wrap = true;
    let px = after(&doc, id, &Large::Displace(work.clone()));
    assert_eq!(px[(5 * W + 230) as usize], [10, 145, 0, 255]);
    work.map = map(128, 128);
    let mut same = doc.clone();
    same.apply_work(id, &SmartWork::from(Large::Displace(work)));
    let canvas = doc.canvas();
    let read = |d: &Document| d.layer(id).unwrap().read_canvas8(canvas);
    assert_eq!(read(&same), read(&doc));
}
