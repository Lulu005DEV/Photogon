//! Spot Healing Brush and Remove in the app.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, settle, with_document};
use photogon::tools::Tool;

/// Vertical stripes of red and blue, four pixels each, with a black blot.
fn striped() -> App {
    let mut h = with_document(100, 70);
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    let layer = tab.doc.layer_mut(id).unwrap();
    for y in 0..70 {
        for x in 0..100 {
            let c = if (x / 4) % 2 == 0 {
                [220, 40, 40, 255]
            } else {
                [30, 30, 160, 255]
            };
            let blot = (44..56).contains(&x) && (28..40).contains(&y);
            layer
                .pixels
                .set8(x, y, if blot { [0, 0, 0, 255] } else { c });
        }
    }
    settle(&mut h);
    h
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

fn is_black(p: [u8; 4]) -> bool {
    p[0] < 20 && p[1] < 20 && p[2] < 20
}

#[test]
fn both_tools_are_built_and_remove_says_basic() {
    assert!(Tool::SpotHeal.available() && Tool::Remove.available());
    assert!(Tool::Remove.label().contains("basic"));
}

#[test]
fn spot_healing_paints_the_blot_out_in_one_step() {
    let mut h = striped();
    let before = steps(&h);
    h.state_mut().tools.options.touch.spot.size = 20.0;
    choose(&mut h, Tool::SpotHeal);
    drag(&mut h, (46.0, 34.0), (54.0, 34.0));
    settle(&mut h);
    for _ in 0..20 {
        h.step();
    }
    assert!(!is_black(pixel(&h, 50, 34)), "{:?}", pixel(&h, 50, 34));
    assert_eq!(steps(&h), before + 1, "one undo step");
    let tab = h.state_mut().tab_mut().unwrap();
    tab.undo();
    assert!(is_black(
        tab.doc.active_layer().unwrap().pixels.get8(50, 34)
    ));
}

#[test]
fn remove_works_through_the_same_path_and_leaves_the_rest_alone() {
    let mut h = striped();
    h.state_mut().tools.options.touch.remove.size = 24.0;
    choose(&mut h, Tool::Remove);
    drag(&mut h, (46.0, 34.0), (54.0, 34.0));
    settle(&mut h);
    for _ in 0..20 {
        h.step();
    }
    assert!(!is_black(pixel(&h, 50, 34)));
    assert_eq!(pixel(&h, 1, 5), [220, 40, 40, 255]);
    assert_eq!(pixel(&h, 5, 5), [30, 30, 160, 255]);
}

#[test]
fn spot_healing_refuses_a_layer_mask() {
    let mut h = striped();
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    tab.edit("mask", |doc| {
        photogon_core::doc::add_mask(doc, id, photogon_core::doc::MaskStart::RevealAll)
    });
    tab.mask_of = Some(id);
    settle(&mut h);
    let before = steps(&h);
    choose(&mut h, Tool::SpotHeal);
    drag(&mut h, (46.0, 34.0), (54.0, 34.0));
    settle(&mut h);
    assert_eq!(steps(&h), before);
    assert!(h.state().status.contains("not on masks"));
}
