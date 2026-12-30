//! Quick Selection, Selection Brush, Object Selection and the Adjustment Brush.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, harness, pixel, run_command, settle, with_document};
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon::tools::pick::AdjustKind;
use photogon_core::{Document, LayerKind};

fn selected(h: &App, x: i32, y: i32) -> u8 {
    let doc = &h.state().tab().unwrap().doc;
    doc.selection.as_ref().map_or(0, |s| s.get(x, y))
}

/// A white picture with a red square (60 to 140) on its own layer.
fn red_square() -> App {
    let mut h = with_document(200, 200);
    run_command(&mut h, Command::NewLayer);
    h.state_mut().foreground = [220, 30, 30, 255];
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (60.0, 60.0), (140.0, 140.0));
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::Deselect);
    h
}

#[test]
fn quick_selection_grows_to_the_edge_of_the_object() {
    let mut h = red_square();
    h.state_mut().tools.options.pick.quick_size = 20.0;
    choose(&mut h, Tool::QuickSelect);
    drag(&mut h, (80.0, 80.0), (120.0, 120.0));
    assert_eq!(selected(&h, 100, 100), 255, "inside");
    assert_eq!(selected(&h, 65, 135), 255, "reaches the corner");
    assert_eq!(selected(&h, 40, 100), 0, "stops at the edge");
    assert_eq!(selected(&h, 20, 20), 0);
}

#[test]
fn quick_selection_adds_a_second_stroke() {
    let mut h = red_square();
    h.state_mut().tools.options.pick.quick_size = 20.0;
    choose(&mut h, Tool::QuickSelect);
    drag(&mut h, (80.0, 80.0), (120.0, 120.0));
    let before = selected(&h, 100, 100);
    // A stroke on the white background adds the background as well.
    drag(&mut h, (20.0, 20.0), (40.0, 40.0));
    assert_eq!((before, selected(&h, 30, 30)), (255, 255));
    assert_eq!(selected(&h, 100, 100), 255, "the first stroke is kept");
}

#[test]
fn alt_takes_away_from_the_selection() {
    let mut h = red_square();
    h.state_mut().tools.options.pick.quick_size = 20.0;
    choose(&mut h, Tool::QuickSelect);
    drag(&mut h, (80.0, 80.0), (120.0, 120.0));
    assert_eq!(selected(&h, 100, 100), 255);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
    h.step();
    drag(&mut h, (80.0, 80.0), (120.0, 120.0));
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.step();
    assert_eq!(selected(&h, 100, 100), 0, "the square was taken away");
}

#[test]
fn selection_brush_stays_inside_the_brush() {
    let mut h = red_square();
    h.state_mut().tools.options.pick.quick_size = 10.0;
    choose(&mut h, Tool::SelectionBrush);
    drag(&mut h, (70.0, 100.0), (130.0, 100.0));
    assert_eq!(selected(&h, 100, 100), 255);
    assert_eq!(
        selected(&h, 100, 80),
        0,
        "outside the brush, inside the square"
    );
}

#[test]
fn object_selection_cuts_the_object_out_of_a_box() {
    let mut h = red_square();
    choose(&mut h, Tool::ObjectSelect);
    drag(&mut h, (40.0, 40.0), (160.0, 160.0));
    assert!(selected(&h, 100, 100) > 200, "the object");
    assert!(selected(&h, 45, 45) < 40, "background inside the box");
    assert_eq!(selected(&h, 10, 10), 0, "outside the box");
}

#[test]
fn a_tiny_object_box_is_refused_with_a_message() {
    let mut h = red_square();
    choose(&mut h, Tool::ObjectSelect);
    drag(&mut h, (90.0, 90.0), (92.0, 92.0));
    assert_eq!(selected(&h, 91, 91), 0);
    assert!(h.state().status.contains("box"), "{}", h.state().status);
}

fn grey() -> App {
    let mut h = harness();
    h.state_mut()
        .new_untitled(Document::new(200, 200, Some([128, 128, 128, 255])));
    settle(&mut h);
    h
}

#[test]
fn adjustment_brush_paints_an_adjustment_into_a_mask() {
    let mut h = grey();
    {
        let pick = &mut h.state_mut().tools.options.pick;
        pick.adjust_kind = AdjustKind::Brightness;
        pick.adjust_amount = 60;
        pick.adjust_size = 40.0;
        pick.adjust_hardness = 1.0;
    }
    choose(&mut h, Tool::AdjustBrush);
    drag(&mut h, (60.0, 100.0), (140.0, 100.0));
    let doc = &h.state().tab().unwrap().doc;
    assert!(matches!(
        doc.active_layer().unwrap().props.kind,
        LayerKind::Adjustment(_)
    ));
    let mask = doc.active_layer().unwrap().mask.as_ref().unwrap();
    assert_eq!((mask.get(100, 100), mask.get(100, 20)), (255, 0));
    assert!(pixel(&h, 100, 100)[0] > 140, "brightened under the stroke");
    assert_eq!(
        pixel(&h, 100, 20),
        [128, 128, 128, 255],
        "untouched elsewhere"
    );
}

#[test]
fn adjustment_brush_is_one_undo_step_and_reuses_its_layer() {
    let mut h = grey();
    h.state_mut().tools.options.pick.adjust_size = 30.0;
    choose(&mut h, Tool::AdjustBrush);
    drag(&mut h, (50.0, 50.0), (90.0, 50.0));
    drag(&mut h, (50.0, 150.0), (90.0, 150.0));
    let count = |h: &App| h.state().tab().unwrap().doc.layer_count();
    assert_eq!(count(&h), 2, "background plus one adjustment layer");
    h.state_mut().tab_mut().unwrap().undo();
    settle(&mut h);
    assert_eq!(count(&h), 2, "the second stroke is undone alone");
    h.state_mut().tab_mut().unwrap().undo();
    settle(&mut h);
    assert_eq!(count(&h), 1, "the first stroke removes the layer");
}
