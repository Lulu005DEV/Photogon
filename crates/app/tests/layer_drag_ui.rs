//! 0.3 Phase 5: dragging rows of the Layers panel, and Alt-click between two.

#![allow(clippy::unwrap_used)]

mod common;

use common::layer_rows::{blank, picture, rect};
use common::mouse::{click_with, hold_drag, let_go};
use common::{App, pixel, settle};
use egui::{Modifiers, PointerButton, pos2};

const ALT: Modifiers = Modifiers::ALT;

#[test]
fn rows_drag_with_everything_picked_and_alt_copies() {
    let (mut h, [one, two, three]) = picture();
    let order = |h: &App| h.state().tab().unwrap().doc.root().to_vec();
    let paper = order(&h)[0];
    let a = blank(&h, "Three");
    click_with(&mut h, a, Modifiers::NONE);
    let b = blank(&h, "Two");
    click_with(&mut h, b, Modifiers::COMMAND);
    // Drop both on the lower half of "One".
    let row = rect(&h, "Row of One");
    let to = pos2(row.center().x, row.bottom() - 3.0);
    hold_drag(&mut h, a, to, PointerButton::Primary, Modifiers::NONE);
    let_go(&mut h, to, PointerButton::Primary);
    assert_eq!(order(&h), [paper, two, three, one]);
    let from = blank(&h, "Two");
    let row = rect(&h, "Row of One");
    let to = pos2(row.center().x, row.top() + 3.0);
    let other = blank(&h, "One");
    click_with(&mut h, other, Modifiers::NONE);
    hold_drag(&mut h, from, to, PointerButton::Primary, ALT);
    let_go(&mut h, to, PointerButton::Primary);
    let now = order(&h);
    assert_eq!(now[..4], [paper, two, three, one]);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.layer(now[4]).unwrap().props.name, "Two copy");
}

#[test]
fn the_middle_of_a_group_takes_a_layer_in() {
    let (mut h, [one, two, three]) = picture();
    let tab = h.state_mut().tab_mut().unwrap();
    let group = tab.doc.group_layers(&[three]).unwrap();
    settle(&mut h);
    let to = rect(&h, "Row of Group 1").center();
    let from = blank(&h, "One");
    hold_drag(&mut h, from, to, PointerButton::Primary, Modifiers::NONE);
    let_go(&mut h, to, PointerButton::Primary);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.siblings(Some(group)), [three, one]);
    assert_eq!(doc.parent_of(two), None);
}

#[test]
fn alt_click_between_two_layers_clips_and_releases() {
    let (mut h, [_, two, _]) = picture();
    let row = rect(&h, "Row of Two");
    let line = pos2(row.center().x, row.bottom());
    let clipped = |h: &App| {
        let doc = &h.state().tab().unwrap().doc;
        doc.layer(two).unwrap().props.clipped
    };
    click_with(&mut h, line, ALT);
    assert!(clipped(&h));
    assert_eq!(pixel(&h, 450, 150), [255; 4], "Two shows only over One");
    click_with(&mut h, line, ALT);
    assert!(!clipped(&h));
}
