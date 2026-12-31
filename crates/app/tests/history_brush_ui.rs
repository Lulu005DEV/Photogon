//! History Brush and Art History Brush in the app.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::history_source::HistorySource;
use photogon::tools::Tool;

const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLUE: [u8; 4] = [30, 30, 200, 255];
const GREEN: [u8; 4] = [30, 200, 30, 255];

fn paint_all(h: &mut App, colour: [u8; 4]) {
    let tab = h.state_mut().tab_mut().unwrap();
    tab.edit("Paint everything", |doc| {
        let id = doc.active.unwrap();
        let layer = doc.layer_mut(id).unwrap();
        for y in 0..60 {
            for x in 0..120 {
                layer.pixels.set8(x, y, colour);
            }
        }
    });
    settle(h);
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

#[test]
fn both_tools_are_built_and_whole() {
    for tool in [Tool::HistoryBrush, Tool::ArtHistoryBrush] {
        assert!(tool.available());
        assert!(!tool.label().contains("basic"), "{}", tool.label());
    }
}

#[test]
fn the_history_brush_paints_the_opened_state_back_in_one_undo_step() {
    let mut h = with_document(120, 60);
    paint_all(&mut h, BLUE);
    h.state_mut().tools.options.history.brush.size = 20.0;
    h.state_mut().tools.options.history.brush.hardness = 1.0;
    choose(&mut h, Tool::HistoryBrush);
    h.step();
    assert!(h.query_all_by_label("Source").count() > 0);
    drag(&mut h, (20.0, 30.0), (60.0, 30.0));
    assert_eq!(pixel(&h, 40, 30), WHITE, "the opened state is back");
    assert_eq!(
        pixel(&h, 40, 5),
        BLUE,
        "away from the stroke it is untouched"
    );
    assert_eq!(steps(&h), 2, "the paint and the stroke");
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 40, 30), BLUE);
}

#[test]
fn a_snapshot_can_be_chosen_as_the_source_and_deleting_keeps_the_choice_right() {
    let mut h = with_document(120, 60);
    paint_all(&mut h, GREEN);
    h.state_mut().tab_mut().unwrap().add_snapshot();
    paint_all(&mut h, BLUE);
    h.state_mut().tab_mut().unwrap().add_snapshot();
    h.state_mut().tab_mut().unwrap().history_source = HistorySource::Snapshot(0);
    h.state_mut().tools.options.history.brush.size = 20.0;
    h.state_mut().tools.options.history.brush.hardness = 1.0;
    paint_all(&mut h, WHITE);
    choose(&mut h, Tool::HistoryBrush);
    drag(&mut h, (20.0, 30.0), (60.0, 30.0));
    assert_eq!(pixel(&h, 40, 30), GREEN, "painted from the first snapshot");
    let tab = h.state_mut().tab_mut().unwrap();
    tab.history_source = HistorySource::Snapshot(1);
    tab.delete_snapshot(0);
    assert_eq!(tab.history_source, HistorySource::Snapshot(0));
    tab.delete_snapshot(0);
    assert_eq!(tab.history_source, HistorySource::Opened);
}

#[test]
fn a_layer_made_after_the_source_cannot_be_painted_from_it() {
    let mut h = with_document(120, 60);
    run_command(&mut h, Command::NewLayer);
    choose(&mut h, Tool::HistoryBrush);
    h.state_mut().status.clear();
    let before = steps(&h);
    drag(&mut h, (20.0, 30.0), (60.0, 30.0));
    assert!(h.state().status.contains("not in the source"));
    assert_eq!(steps(&h), before, "nothing was painted");
}

#[test]
fn the_art_history_brush_daubs_in_the_source_colours() {
    let mut h = with_document(120, 60);
    paint_all(&mut h, BLUE);
    h.state_mut().tab_mut().unwrap().history_source = HistorySource::Opened;
    h.state_mut().tools.options.history.art_area = 16.0;
    h.state_mut().tools.options.history.art_brush.size = 6.0;
    choose(&mut h, Tool::ArtHistoryBrush);
    h.step();
    for label in ["Style", "Area", "Tolerance"] {
        assert!(h.query_all_by_label(label).count() > 0, "{label}");
    }
    drag(&mut h, (20.0, 30.0), (100.0, 30.0));
    let changed = (20..100).filter(|&x| pixel(&h, x, 30) != BLUE).count();
    assert!(changed > 10, "white daubs along the stroke: {changed}");
    assert_eq!(
        pixel(&h, 60, 3),
        BLUE,
        "far from the stroke nothing changed"
    );
    assert_eq!(steps(&h), 2);
}

#[test]
fn the_history_tools_refuse_to_work_on_a_mask() {
    let mut h = with_document(120, 60);
    run_command(&mut h, Command::MaskRevealAll);
    for tool in [Tool::HistoryBrush, Tool::ArtHistoryBrush] {
        choose(&mut h, tool);
        h.state_mut().status.clear();
        drag(&mut h, (20.0, 30.0), (50.0, 30.0));
        assert!(
            h.state().status.contains("not on masks"),
            "{}",
            tool.label()
        );
    }
}

#[test]
fn an_earlier_history_step_can_be_the_source_without_disturbing_the_history() {
    let mut h = with_document(120, 60);
    paint_all(&mut h, GREEN); // step 1
    paint_all(&mut h, BLUE); // step 2
    paint_all(&mut h, WHITE); // step 3
    run_command(&mut h, Command::Undo); // back at step 2, step 3 can be redone
    h.state_mut().tab_mut().unwrap().use_step_as_source(1);
    h.state_mut().tools.options.history.brush.size = 20.0;
    h.state_mut().tools.options.history.brush.hardness = 1.0;
    choose(&mut h, Tool::HistoryBrush);
    drag(&mut h, (20.0, 30.0), (60.0, 30.0));
    assert_eq!(pixel(&h, 40, 30), GREEN, "painted from step 1");
    assert_eq!(pixel(&h, 40, 5), BLUE, "the rest is still step 2");
    assert_eq!(steps(&h), 3, "two paints and the stroke");
    assert!(h.state().tab().unwrap().source_name().starts_with("Step 1"));
}

#[test]
fn a_step_that_was_discarded_falls_back_with_a_message() {
    let mut h = with_document(120, 60);
    paint_all(&mut h, GREEN);
    paint_all(&mut h, BLUE);
    h.state_mut().tab_mut().unwrap().use_step_as_source(2);
    run_command(&mut h, Command::Undo);
    run_command(&mut h, Command::Undo);
    // A new edit throws the two undone steps away. White on white would not
    // be one: it changes nothing.
    paint_all(&mut h, [0, 0, 0, 255]);
    choose(&mut h, Tool::HistoryBrush);
    h.state_mut().status.clear();
    drag(&mut h, (20.0, 30.0), (60.0, 30.0));
    assert!(h.state().status.contains("not in the source"));
}
