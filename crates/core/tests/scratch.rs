//! Tiles on the scratch disk: they leave memory, come back when read, and
//! stay the same tile wherever they are. One test program with one test, as
//! the memory is counted for the whole program.

#![allow(clippy::unwrap_used)]

use photogon_core::history::History;
use photogon_core::rest::{self, Keep, Round};
use photogon_core::{Document, Layer};

/// A picture of 1024 by 1024 in which every tile is different.
fn picture() -> Document {
    let mut doc = Document::new(1024, 1024, Some([255; 4]));
    let id = doc.allocate_id();
    let mut layer = Layer::raster(id, "Noise");
    for y in (0..1024).step_by(4) {
        for x in (0..1024).step_by(4) {
            let v = (x * 7 + y * 13) as u8;
            layer.pixels.set8(x, y, [v, 255 - v, v / 2, 255]);
        }
    }
    doc.insert_top(layer);
    doc
}

fn sum(doc: &Document) -> u64 {
    let layers = doc.layers();
    let all = layers.flat_map(|l| l.pixels.read_rect(doc.canvas()));
    all.map(|p| (p[0] * 255.0) as u64 + (p[1] * 255.0) as u64 * 3)
        .sum()
}

#[test]
fn tiles_rest_on_the_disk_and_come_back_as_they_were() {
    let folder = std::env::temp_dir().join(format!("photogon-scratch-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    // What a crash left behind goes when the disk is opened.
    let old = folder.join("photogon-scratch-1-0.tmp");
    std::fs::write(&old, b"old").unwrap();

    let mut doc = picture();
    let opened = doc.clone();
    let mut other = picture();
    let before = doc.clone();
    let id = doc.active.unwrap();
    for i in 0..1024 {
        doc.layer_mut(id).unwrap().pixels.set8(i, i, [1, 2, 3, 255]);
    }
    let mut history = History::default();
    assert!(history.commit("Line", &before, &doc));
    drop(before);
    let (now, then, beside) = (sum(&doc), sum(&opened), sum(&other));

    let keep = Keep::default();
    assert!(Round::new(&keep, 1).is_none(), "no scratch disk yet");
    rest::open(&folder).unwrap();
    assert!(!old.exists());
    let full = rest::in_memory();

    // The picture in front stays; its past and the other picture go.
    let mut keep = Keep::default();
    doc.keep(&mut keep);
    let mut opened = opened;
    let mut round = Round::new(&keep, usize::MAX).unwrap();
    history.rest(&mut round);
    opened.rest(&mut round);
    other.rest(&mut round);
    let freed = round.end().unwrap();
    assert!(freed > 8 << 20, "{freed}");
    assert_eq!(rest::in_memory(), full - freed);
    assert_eq!(rest::in_use(), freed as u64);

    // Reading brings them back.
    assert_eq!(sum(&other), beside);
    assert_eq!(sum(&opened), then);
    assert_eq!(sum(&doc), now);
    assert!(history.undo(&mut doc));
    assert_eq!(sum(&doc), then);
    assert!(
        doc.layer(id)
            .unwrap()
            .pixels
            .same_as(&opened.layer(id).unwrap().pixels),
        "undone is the very same tiles as opened"
    );
    assert!(history.redo(&mut doc));
    assert_eq!(sum(&doc), now);

    // A second time costs no new room on the disk, and writing to a tile
    // that rests changes only that one.
    let used = rest::in_use();
    let keep = Keep::default();
    let mut round = Round::new(&keep, usize::MAX).unwrap();
    other.rest(&mut round);
    assert!(round.end().unwrap() > 0);
    assert_eq!(rest::in_use(), used);
    let copy = other.clone();
    let id = other.active.unwrap();
    other
        .layer_mut(id)
        .unwrap()
        .pixels
        .set8(5, 5, [9, 9, 9, 255]);
    assert_eq!(sum(&copy), beside);
    assert_ne!(sum(&other), beside);
    assert!(!rest::lost_something());
    drop((other, copy, opened, history, doc));
    assert_eq!(
        (rest::in_memory(), rest::in_use()),
        (0, 0),
        "nothing is left"
    );
    rest::close();
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    std::fs::remove_dir(&folder).unwrap();
}
