//! Moving chosen things leaves nothing of them behind.
#![allow(clippy::unwrap_used)]

mod cuts;

use cuts::*;
use photogon_core::paint::fill::FloodSettings;
use photogon_core::select::{self, Floating, SelectOp, pixels};
use photogon_core::{Depth, IRect};

#[test]
fn nothing_stays_where_a_thing_was_moved_from() {
    for (shape, form) in [("box", boxy()), ("disc", disc())] {
        for depth in [Depth::Eight, Depth::Sixteen] {
            for (way, choose) in ways() {
                let (mut doc, id) = painted(&form, Some([255; 3]), depth);
                choose(&mut doc, &form);
                let float = Floating::lift(&doc, id, false).unwrap();
                let moved = float.placed(&doc, (180, 90)).unwrap();
                let there = IRect::new(230, 150, 170, 150);
                let left = stain(&moved, id, [255; 4], Some(there));
                assert!(left <= 5, "{shape}, {way}, {depth:?}: {left}");
            }
        }
    }
}

#[test]
fn it_takes_nothing_of_the_old_background_along() {
    let form = disc();
    for (way, choose) in ways() {
        let (mut doc, id) = painted(&form, Some([255; 3]), Depth::Eight);
        choose(&mut doc, &form);
        let piece = doc.layer_via_selection(id, true).unwrap();
        // Every pixel of the piece is red, however little of it there is.
        for p in doc.layer(piece).unwrap().read_canvas8(all()) {
            let far = (0..3).map(|c| p[c].abs_diff(RED[c])).max().unwrap();
            assert!(p[3] < 13 || far <= 6, "{way}: {p:?}");
        }
    }
}

#[test]
fn a_piece_moved_again_and_again_stays_whole() {
    let form = disc();
    let (mut doc, id) = painted(&form, Some([255; 3]), Depth::Eight);
    let before = doc.layer(id).unwrap().read_canvas8(all());
    for step in 0..8 {
        wand(&mut doc, (120 + step * 20, 120));
        let float = Floating::lift(&doc, id, false).unwrap();
        doc = float.placed(&doc, (20, 0)).unwrap();
        select::deselect(&mut doc);
    }
    let after = doc.layer(id).unwrap().read_canvas8(all().translate(160, 0));
    let far = before
        .iter()
        .zip(&after)
        .enumerate()
        .filter(|(i, _)| i % (W as usize) < 200)
        .map(|(_, (a, b))| (0..4).map(|c| a[c].abs_diff(b[c])).max().unwrap())
        .max();
    assert!(far <= Some(12), "{far:?}");
}

#[test]
fn a_move_back_to_the_start_changes_nothing() {
    let form = disc();
    let (mut doc, id) = painted(&form, None, Depth::Eight);
    let before = doc.layer(id).unwrap().read_canvas8(all());
    wand(&mut doc, (120, 120));
    let float = Floating::lift(&doc, id, false).unwrap();
    let away = float.placed(&doc, (30, 0)).unwrap();
    let back = float.moved((30, 0)).placed(&away, (-30, 0)).unwrap();
    assert_eq!(back.layer(id).unwrap().read_canvas8(all()), before);
}

#[test]
fn a_feathered_selection_still_fades() {
    let (mut doc, id) = painted(&boxy(), Some([255; 3]), Depth::Eight);
    let area = select::rectangle(IRect::new(100, 100, 50, 40), all());
    select::apply(&mut doc, area, SelectOp::Replace, 5.0);
    let weights = doc.selection.as_ref().unwrap().read_rect(all());
    pixels::clear(&mut doc, id);
    let px = doc.layer(id).unwrap().read_canvas8(all());
    for (i, w) in weights.iter().enumerate().filter(|(_, w)| **w > 0) {
        let want = f32::from(RED[0]) + (255.0 - f32::from(RED[0])) * f32::from(*w) / 255.0;
        assert!((f32::from(px[i][0]) - want).abs() <= 1.0, "{w} {:?}", px[i]);
    }
}

#[test]
fn a_hard_wand_stays_hard() {
    let (mut doc, _) = painted(&disc(), Some([255; 3]), Depth::Eight);
    let settings = FloodSettings::default();
    select::wand(&mut doc, (120, 120), settings, SelectOp::Replace, 0.0);
    let all = doc.selection.as_ref().unwrap().read_rect(all());
    assert!(all.iter().all(|w| matches!(w, 0 | 255)));
}
