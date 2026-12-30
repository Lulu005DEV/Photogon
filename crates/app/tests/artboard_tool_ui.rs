//! 0.3 Phase 15: the Artboard tool.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, run_command, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::tools::Tool;
use photogon_core::doc::Side;
use photogon_core::{Document, IRect, LayerId};

fn doc(h: &App) -> &Document {
    &h.state().tab().unwrap().doc
}

fn board(h: &App, id: LayerId) -> IRect {
    doc(h).artboard(id).unwrap().rect()
}

/// A 400 x 300 page, with an artboard drawn at 50, 50 of 100 x 100.
fn one() -> (App, LayerId) {
    let mut h = with_document(400, 300);
    choose(&mut h, Tool::Artboard);
    drag(&mut h, (50.0, 50.0), (150.0, 150.0));
    let id = doc(&h).active.unwrap();
    assert_eq!(board(&h, id), IRect::new(50, 50, 100, 100));
    (h, id)
}

#[test]
fn an_artboard_is_drawn_moved_and_resized() {
    let (mut h, id) = one();
    drag(&mut h, (100.0, 100.0), (130.0, 110.0));
    assert_eq!(board(&h, id), IRect::new(80, 60, 100, 100));
    // Its lower right handle.
    drag(&mut h, (180.0, 160.0), (200.0, 200.0));
    assert_eq!(board(&h, id), IRect::new(80, 60, 120, 140));
    run_command(&mut h, C::Undo);
    run_command(&mut h, C::Undo);
    assert_eq!(board(&h, id), IRect::new(50, 50, 100, 100));
}

#[test]
fn plus_adds_one_beside_and_the_canvas_grows_to_the_left() {
    let (mut h, id) = one();
    let view = h.state().tab().unwrap().view;
    let buttons = photogon::tools::board_parts::plus_buttons(h.state(), view);
    let left = buttons.iter().find(|b| b.0 == Side::Left).unwrap().1;
    common::mouse::click_at(&mut h, left, egui::PointerButton::Primary);
    settle(&mut h);
    let made = doc(&h).active.unwrap();
    assert_ne!(made, id);
    // It would lie at -114, so everything moved over by as much.
    assert_eq!(board(&h, made), IRect::new(0, 50, 100, 100));
    assert_eq!(board(&h, id), IRect::new(164, 50, 100, 100));
    assert_eq!(doc(&h).width, 514);
}

#[test]
fn a_layer_dropped_on_an_artboard_goes_into_it_and_out_again() {
    let (mut h, id) = one();
    run_command(&mut h, C::NewLayer);
    let layer = doc(&h).active.unwrap();
    {
        let tab = h.state_mut().tab_mut().unwrap();
        tab.doc.move_layer(layer, None, 1);
        let l = tab.doc.layer_mut(layer).unwrap();
        for (x, y) in (300..320).flat_map(|x| (100..120).map(move |y| (x, y))) {
            l.pixels.set8(x, y, [255, 0, 0, 255]);
        }
        tab.doc.active = Some(layer);
        tab.chosen = vec![layer];
    }
    settle(&mut h);
    choose(&mut h, Tool::Move);
    drag(&mut h, (310.0, 110.0), (100.0, 110.0));
    assert_eq!(doc(&h).parent_of(layer), Some(id));
    drag(&mut h, (100.0, 110.0), (310.0, 110.0));
    assert_eq!(doc(&h).parent_of(layer), None);
}

#[test]
fn a_size_from_the_list_changes_the_artboard() {
    let (mut h, id) = one();
    h.get_by_label("Artboard size").click();
    settle(&mut h);
    h.get_by_label("Phone, tall  1170 × 2532").click();
    settle(&mut h);
    let r = board(&h, id);
    assert_eq!((r.w, r.h), (1170, 2532));
    assert_eq!(doc(&h).height, 2582, "the canvas follows");
}
