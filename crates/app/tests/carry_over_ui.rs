//! 0.3 Phase 6: layers and selected pixels dragged from one document to
//! another, the layers under the pointer, and text under the Move tool.

#![allow(clippy::unwrap_used)]

mod common;

use common::layer_rows::{blank, picture};
use common::mouse::{click_at, double_click, hold_drag, let_go, move_to};
use common::{App, choose, drag, frames, run, screen, settle, steps, text_layer};
use egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::Queryable;
use photogon::canvas::cursors::{Carries, carries};
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::{Document, IRect};

/// The three-layer picture in front and a white 800 × 600 one, `Other`,
/// behind it.
fn two() -> App {
    let (mut h, _) = picture();
    let doc = Document::new(800, 600, Some([255; 4]));
    h.state_mut().new_untitled(doc);
    h.state_mut().tab_mut().unwrap().name = "Other".into();
    settle(&mut h);
    h.state_mut().switch_to(0);
    settle(&mut h);
    h
}

fn other_tab(h: &App) -> Pos2 {
    h.get_by_label_contains("Other @").rect().center()
}

/// Holds what is being dragged over the other tab until it comes forward.
fn to_other(h: &mut App) {
    let at = other_tab(h);
    move_to(h, at);
    h.run_steps(30);
    settle(h);
    assert_eq!(h.state().tab().unwrap().name, "Other");
}

fn names(h: &App) -> Vec<String> {
    let doc = &h.state().tab().unwrap().doc;
    let rows = doc.rows();
    let names = rows.iter().map(|r| doc.layer(r.id).unwrap());
    names.map(|l| l.props.name.clone()).collect()
}

fn active_bounds(h: &App) -> IRect {
    let doc = &h.state().tab().unwrap().doc;
    doc.active_layer().unwrap().pixel_bounds()
}

fn drop_at(h: &mut App, to: (f32, f32), modifiers: Modifiers) {
    let at = screen(h, to.0, to.1);
    h.input_mut()
        .events
        .push(Event::ModifiersChanged(modifiers));
    move_to(h, at);
    let_go(h, at, PointerButton::Primary);
}

#[test]
fn a_layer_dragged_onto_another_tab_is_copied_in_where_it_is_dropped() {
    let mut h = two();
    choose(&mut h, Tool::Move);
    // Layer Three is at (400, 200), 100 × 100.
    let (a, b) = (screen(&h, 430.0, 240.0), other_tab(&h));
    hold_drag(&mut h, a, b, PointerButton::Primary, Modifiers::NONE);
    to_other(&mut h);
    drop_at(&mut h, (230.0, 340.0), Modifiers::NONE);
    assert_eq!(names(&h), ["Three", "Background"]);
    assert_eq!(active_bounds(&h), IRect::new(200, 300, 100, 100));
    assert_eq!(steps(&h), 1, "one step");
    h.state_mut().switch_to(0);
    settle(&mut h);
    assert_eq!(steps(&h), 0, "the picture it came from is as it was");
    assert_eq!(active_bounds(&h), IRect::new(400, 200, 100, 100));
}

#[test]
fn shift_keeps_the_place_it_had() {
    let mut h = two();
    choose(&mut h, Tool::Move);
    let (a, b) = (screen(&h, 430.0, 240.0), other_tab(&h));
    hold_drag(&mut h, a, b, PointerButton::Primary, Modifiers::NONE);
    to_other(&mut h);
    drop_at(&mut h, (100.0, 100.0), Modifiers::SHIFT);
    assert_eq!(active_bounds(&h), IRect::new(400, 200, 100, 100));
}

#[test]
fn letting_go_on_the_tab_itself_puts_it_in_the_middle() {
    let mut h = two();
    choose(&mut h, Tool::Move);
    let (a, b) = (screen(&h, 430.0, 240.0), other_tab(&h));
    hold_drag(&mut h, a, b, PointerButton::Primary, Modifiers::NONE);
    let_go(&mut h, b, PointerButton::Primary);
    assert_eq!(h.state().tab().unwrap().name, "Other");
    assert_eq!(active_bounds(&h), IRect::new(350, 250, 100, 100));
}

#[test]
fn selected_pixels_are_carried_over_without_the_rest() {
    let mut h = two();
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (420.0, 220.0), (460.0, 250.0));
    choose(&mut h, Tool::Move);
    let before = steps(&h);
    let (a, b) = (screen(&h, 430.0, 230.0), other_tab(&h));
    hold_drag(&mut h, a, b, PointerButton::Primary, Modifiers::NONE);
    to_other(&mut h);
    drop_at(&mut h, (110.0, 60.0), Modifiers::NONE);
    assert_eq!(active_bounds(&h), IRect::new(100, 50, 40, 30));
    assert!(h.state().tab().unwrap().doc.selection.is_none());
    h.state_mut().switch_to(0);
    assert_eq!(steps(&h), before);
    assert_eq!(active_bounds(&h), IRect::new(400, 200, 100, 100));
}

#[test]
fn layers_go_over_from_the_layers_panel_too() {
    let mut h = two();
    let (a, b) = (blank(&h, "Two"), other_tab(&h));
    hold_drag(&mut h, a, b, PointerButton::Primary, Modifiers::NONE);
    to_other(&mut h);
    drop_at(&mut h, (400.0, 300.0), Modifiers::NONE);
    assert_eq!(names(&h), ["Two", "Background"]);
    // Nothing on the picture was grabbed, so its middle goes to the pointer.
    assert_eq!(active_bounds(&h), IRect::new(250, 150, 300, 300));
}

#[test]
fn the_right_button_lists_the_layers_under_the_pointer() {
    let (mut h, [one, two, _]) = picture();
    choose(&mut h, Tool::Move);
    let at = screen(&h, 250.0, 200.0);
    click_at(&mut h, at, PointerButton::Secondary);
    // One, Two and the Background are there, Three is not.
    let menu = |h: &App, name: &str| h.query_all_by_label(name).count();
    assert!(menu(&h, "One") > 0 && menu(&h, "Background") > 0);
    let entry = |h: &mut App, name: &str| {
        let all: Vec<_> = h.get_all_by_label(name).collect();
        all.last().unwrap().click();
    };
    entry(&mut h, "One");
    settle(&mut h);
    let tab = h.state().tab().unwrap();
    assert_eq!((tab.doc.active, &tab.chosen[..]), (Some(one), &[one][..]));
    // With a brush, Ctrl and the right button ask the same.
    choose(&mut h, Tool::Brush);
    let at = screen(&h, 350.0, 350.0);
    move_to(&mut h, at);
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::COMMAND,
        });
        h.input_mut()
            .events
            .push(Event::ModifiersChanged(Modifiers::COMMAND));
        h.step();
    }
    h.input_mut()
        .events
        .push(Event::ModifiersChanged(Modifiers::NONE));
    frames(&mut h);
    assert!(h.state().tools.picker.is_none());
    entry(&mut h, "Two");
    settle(&mut h);
    assert_eq!(h.state().tab().unwrap().doc.active, Some(two));
}

#[test]
fn a_double_click_with_the_move_tool_edits_text() {
    let (mut h, _) = picture();
    text_layer(&mut h, (60.0, 200.0), "HELLO");
    choose(&mut h, Tool::Move);
    let b = active_bounds(&h);
    let middle = (b.x as f32 + b.w as f32 / 2.0, b.y as f32 + b.h as f32 / 2.0);
    let at = screen(&h, middle.0, middle.1);
    double_click(&mut h, at);
    h.run_steps(4);
    assert!(h.state().tools.text.is_some(), "typing has begun");
    let before = h.state().tab().unwrap().doc.rows().len();
    // "v" is a letter now, not the Move tool.
    h.key_press(egui::Key::V);
    h.input_mut().events.push(Event::Text("v".into()));
    settle(&mut h);
    assert!(h.state().tools.text.is_some());
    h.get_by_label("Done (Ctrl+Enter)").click();
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.rows().len(), before, "no new layer");
    let photogon_core::LayerKind::Text(spec) = &doc.active_layer().unwrap().props.kind else {
        unreachable!("still text");
    };
    assert_eq!(spec.text, "v");
}

#[test]
fn ctrl_over_a_selection_would_cut_it_out() {
    let (mut h, _) = picture();
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (100.0, 100.0), (300.0, 300.0));
    let app = h.state();
    let at = |x, y| egui::pos2(x, y);
    assert_eq!(carries(app, false, at(200.0, 200.0)), Carries::Nothing);
    assert_eq!(carries(app, true, at(200.0, 200.0)), Carries::Pixels);
    assert_eq!(carries(app, true, at(400.0, 200.0)), Carries::Layer);
    choose(&mut h, Tool::Move);
    assert_eq!(carries(h.state(), false, at(200.0, 200.0)), Carries::Pixels);
    run(&mut h, Command::Deselect);
    assert_eq!(carries(h.state(), false, at(200.0, 200.0)), Carries::Layer);
}
