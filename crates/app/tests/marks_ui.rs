//! Colour Sampler, Ruler, Count and Note in the app.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, button, choose, drag, screen, settle, with_document};
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;
use photogon_core::doc::Marks;

fn marks(h: &App) -> Marks {
    h.state().tab().unwrap().doc.extras.marks.clone()
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

fn click(h: &mut App, at: (f32, f32), modifiers: Modifiers) {
    let p = screen(h, at.0, at.1);
    h.event(Event::ModifiersChanged(modifiers));
    h.input_mut().events.push(Event::PointerMoved(p));
    h.step();
    button(h, p, true);
    h.step();
    button(h, p, false);
    settle(h);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.step();
}

fn plain(h: &mut App, at: (f32, f32)) {
    click(h, at, Modifiers::NONE);
}

#[test]
fn up_to_four_samplers_can_be_pinned_each_in_one_undo_step() {
    let mut h = with_document(100, 80);
    choose(&mut h, Tool::ColorSampler);
    let before = steps(&h);
    for x in [10.0, 30.0, 50.0, 70.0] {
        plain(&mut h, (x, 20.0));
    }
    assert_eq!(
        marks(&h).samplers,
        vec![(10, 20), (30, 20), (50, 20), (70, 20)]
    );
    assert_eq!(steps(&h), before + 4);
    plain(&mut h, (90.0, 60.0));
    assert_eq!(marks(&h).samplers.len(), 4);
    assert!(
        h.state().status.contains("four color samplers"),
        "{}",
        h.state().status
    );
    assert_eq!(steps(&h), before + 4);
    h.state_mut().tab_mut().unwrap().undo();
    assert_eq!(marks(&h).samplers.len(), 3);
}

#[test]
fn alt_click_removes_a_sampler_and_a_drag_moves_one() {
    let mut h = with_document(100, 80);
    choose(&mut h, Tool::ColorSampler);
    plain(&mut h, (10.0, 20.0));
    plain(&mut h, (50.0, 20.0));
    let before = steps(&h);
    drag(&mut h, (10.0, 20.0), (30.0, 40.0));
    assert_eq!(marks(&h).samplers, vec![(30, 40), (50, 20)]);
    assert_eq!(steps(&h), before + 1);
    click(&mut h, (50.0, 20.0), Modifiers::ALT);
    assert_eq!(marks(&h).samplers, vec![(30, 40)]);
}

#[test]
fn the_ruler_measures_and_an_end_can_be_dragged() {
    let mut h = with_document(100, 80);
    choose(&mut h, Tool::Ruler);
    let before = steps(&h);
    drag(&mut h, (10.0, 10.0), (40.0, 50.0));
    let r = marks(&h).ruler.unwrap();
    assert!((r.length() - 50.0).abs() < 0.2, "{r:?}");
    assert!((r.from.0 - 10.0).abs() < 0.1 && (r.from.1 - 10.0).abs() < 0.1);
    assert_eq!(steps(&h), before + 1);
    drag(&mut h, (40.0, 50.0), (70.0, 10.0));
    let r = marks(&h).ruler.unwrap();
    assert!((r.from.0 - 10.0).abs() < 0.1, "the other end stays: {r:?}");
    assert!(
        (r.to.0 - 70.0).abs() < 0.2 && (r.to.1 - 10.0).abs() < 0.2,
        "{r:?}"
    );
    assert_eq!(steps(&h), before + 2);
    h.state_mut().tab_mut().unwrap().undo();
    assert!((marks(&h).ruler.unwrap().to.0 - 40.0).abs() < 0.2);
}

#[test]
fn shift_keeps_the_ruler_to_45_degree_steps() {
    let mut h = with_document(100, 80);
    choose(&mut h, Tool::Ruler);
    h.event(Event::ModifiersChanged(Modifiers::SHIFT));
    drag(&mut h, (10.0, 10.0), (60.0, 20.0));
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.step();
    let r = marks(&h).ruler.unwrap();
    assert!((r.to.1 - r.from.1).abs() < 0.1, "flat: {r:?}");
    assert!(r.angle().abs() < 0.1);
}

#[test]
fn a_click_with_the_ruler_changes_nothing() {
    let mut h = with_document(100, 80);
    choose(&mut h, Tool::Ruler);
    let before = steps(&h);
    plain(&mut h, (30.0, 30.0));
    assert!(marks(&h).ruler.is_none());
    assert_eq!(steps(&h), before);
}

#[test]
fn count_numbers_points_and_alt_click_removes_the_nearest() {
    let mut h = with_document(100, 80);
    choose(&mut h, Tool::Count);
    let before = steps(&h);
    for x in [10.0, 30.0, 50.0] {
        plain(&mut h, (x, 40.0));
    }
    assert_eq!(marks(&h).counts.len(), 3);
    assert_eq!(steps(&h), before + 3);
    assert!(
        h.state().status.contains("Count: 3"),
        "{}",
        h.state().status
    );
    click(&mut h, (31.0, 41.0), Modifiers::ALT);
    assert_eq!(marks(&h).counts, vec![(10, 40), (50, 40)]);
    h.get_by_label("Clear counts").click();
    settle(&mut h);
    assert!(marks(&h).counts.is_empty());
    h.state_mut().tab_mut().unwrap().undo();
    assert_eq!(marks(&h).counts.len(), 2);
}

#[test]
fn a_click_outside_the_picture_counts_nothing() {
    let mut h = with_document(100, 80);
    choose(&mut h, Tool::Count);
    plain(&mut h, (130.0, 40.0));
    assert!(marks(&h).counts.is_empty());
}

#[test]
fn a_note_is_placed_by_a_click_and_its_text_is_typed_in_the_bar() {
    let mut h = with_document(100, 80);
    choose(&mut h, Tool::Note);
    let before = steps(&h);
    plain(&mut h, (20.0, 30.0));
    assert_eq!(marks(&h).notes.len(), 1);
    assert_eq!(steps(&h), before + 1);
    h.step();
    h.get_by_label("Note text").click();
    h.step();
    h.get_by_label("Note text").type_text("fix the sky");
    h.step();
    h.key_press(Key::Escape);
    settle(&mut h);
    for _ in 0..4 {
        h.step();
    }
    assert_eq!(marks(&h).notes[0].text, "fix the sky");
    assert_eq!(steps(&h), before + 2);
    drag(&mut h, (20.0, 30.0), (60.0, 50.0));
    assert_eq!(marks(&h).notes[0].at, (60, 50));
    assert_eq!(steps(&h), before + 3);
    click(&mut h, (60.0, 50.0), Modifiers::ALT);
    assert!(marks(&h).notes.is_empty());
}

#[test]
fn the_measurements_panel_reads_the_colour_under_a_sampler_live() {
    let mut h = with_document(100, 80);
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    tab.doc
        .layer_mut(id)
        .unwrap()
        .pixels
        .set8(10, 20, [255, 0, 0, 255]);
    settle(&mut h);
    choose(&mut h, Tool::ColorSampler);
    plain(&mut h, (10.5, 20.5));
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Measurements);
    for _ in 0..3 {
        h.step();
    }
    let text = "1: 10, 20   R 255 G 0 B 0   A 255   #FF0000";
    h.get_by_label(text);
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    tab.doc
        .layer_mut(id)
        .unwrap()
        .pixels
        .set8(10, 20, [0, 0, 255, 255]);
    settle(&mut h);
    h.step();
    h.get_by_label("1: 10, 20   R 0 G 0 B 255   A 255   #0000FF");
}

#[test]
fn the_marks_are_kept_when_a_project_is_saved_and_opened() {
    let mut h = with_document(100, 80);
    choose(&mut h, Tool::Count);
    plain(&mut h, (10.0, 10.0));
    choose(&mut h, Tool::Note);
    plain(&mut h, (50.0, 40.0));
    choose(&mut h, Tool::Slice);
    drag(&mut h, (5.0, 5.0), (45.0, 35.0));
    let saved = marks(&h);
    let path = common::temp_path("marks-roundtrip.photogon");
    let _ = std::fs::remove_file(&path);
    h.state_mut().picker = Box::new(common::FixedPicker(path.clone()));
    common::run_command(&mut h, photogon::commands::Command::SaveCopy);
    settle(&mut h);
    let back = photogon_core::io::open(&path).unwrap();
    assert_eq!(back.doc.extras.marks, saved);
    assert!(!saved.is_empty());
}

#[test]
fn the_i_key_reaches_every_measuring_tool_in_turn() {
    let mut h = with_document(20, 20);
    choose(&mut h, Tool::Eyedropper);
    let order = [
        Tool::ColorSampler,
        Tool::Ruler,
        Tool::Note,
        Tool::Count,
        Tool::Eyedropper,
    ];
    for tool in order {
        h.state_mut().tools.press(Key::I, true);
        assert_eq!(h.state().tools.current, tool);
    }
}
