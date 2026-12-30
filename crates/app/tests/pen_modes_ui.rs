//! The Pen: shape layers, Auto Add/Delete, the point tools, the Work Path
//! and what the Paths panel makes of a path.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, screen, settle, triangle, with_document};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;
use photogon::tools::path_actions::{self as actions, StrokeWith};
use photogon::tools::shape_options::DrawMode;
use photogon_core::LayerKind;
use photogon_core::doc::PenPath;
use photogon_core::select::SelectOp;

const RED: [u8; 4] = [255, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

fn current(h: &App) -> PenPath {
    let app = h.state();
    app.tools.pen.current(app.tab().unwrap()).unwrap()
}

fn points(h: &App) -> usize {
    current(h).subpaths[0].anchors.len()
}

fn click(h: &mut App, at: (f32, f32)) {
    drag(h, at, at);
}

/// A triangle over tile edges, finished, with the Pen in hand.
fn shape(mode: DrawMode) -> App {
    let mut h = with_document(600, 400);
    h.state_mut().foreground = RED;
    h.state_mut().tools.options.shape.pen_mode = mode;
    triangle(&mut h, (100.0, 50.0), (500.0, 50.0), (300.0, 350.0));
    settle(&mut h);
    h
}

#[test]
fn shape_mode_makes_a_shape_layer_that_the_pen_goes_on_editing() {
    let mut h = shape(DrawMode::Shape);
    let doc = &h.state().tab().unwrap().doc;
    let layer = doc.active_layer().unwrap();
    assert!(matches!(layer.props.kind, LayerKind::Shape(_)));
    assert_eq!(layer.props.name, "Shape 1");
    assert_eq!(doc.rows().len(), 2);
    assert_eq!(pixel(&h, 300, 150), RED);
    assert_eq!(current(&h).name, "Shape 1 Shape Path");
    // Direct Selection moves a point and the picture follows.
    choose(&mut h, Tool::DirectSelect);
    drag(&mut h, (300.0, 350.0), (300.0, 100.0));
    assert_eq!(pixel(&h, 300, 150), WHITE);
}

#[test]
fn a_new_line_beside_a_shape_makes_another_layer() {
    let mut h = shape(DrawMode::Shape);
    choose(&mut h, Tool::Pen);
    for p in [(20.0, 380.0), (60.0, 380.0), (40.0, 340.0), (20.0, 380.0)] {
        common::click_apart(&mut h, p);
    }
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.rows().len(), 3);
    assert_eq!(doc.active_layer().unwrap().props.name, "Shape 2");
}

#[test]
fn clicks_on_the_path_add_points_and_clicks_on_points_remove_them() {
    let mut h = shape(DrawMode::Path);
    choose(&mut h, Tool::Pen);
    assert_eq!(points(&h), 3);
    common::click_apart(&mut h, (300.0, 50.0));
    assert_eq!(points(&h), 4, "added on the top edge");
    choose(&mut h, Tool::Move);
    choose(&mut h, Tool::Pen);
    common::click_apart(&mut h, (300.0, 50.0));
    assert_eq!(points(&h), 3, "and gone again");
    h.state_mut().tools.options.shape.auto_add_delete = false;
    common::click_apart(&mut h, (300.0, 50.0));
    assert_eq!(current(&h).subpaths.len(), 2, "off: it starts a new line");
}

#[test]
fn the_point_tools_delete_and_convert() {
    let mut h = shape(DrawMode::Path);
    choose(&mut h, Tool::ConvertPoint);
    drag(&mut h, (300.0, 350.0), (400.0, 350.0));
    let a = current(&h).subpaths[0].anchors[2];
    assert_eq!((a.after, a.before), ([400.0, 350.0], [200.0, 350.0]));
    // A handle dragged with Convert Point moves alone.
    drag(&mut h, (400.0, 350.0), (400.0, 300.0));
    let a = current(&h).subpaths[0].anchors[2];
    assert_eq!((a.after, a.before), ([400.0, 300.0], [200.0, 350.0]));
    click(&mut h, (300.0, 350.0));
    assert!(current(&h).subpaths[0].anchors[2].is_corner());
    choose(&mut h, Tool::DeleteAnchor);
    click(&mut h, (300.0, 350.0));
    assert_eq!(points(&h), 2);
}

#[test]
fn ctrl_with_the_pen_is_direct_selection() {
    let mut h = shape(DrawMode::Path);
    choose(&mut h, Tool::Pen);
    let (a, b) = (screen(&h, 100.0, 50.0), screen(&h, 150.0, 90.0));
    common::mouse::drag_with(&mut h, a, b, Modifiers::COMMAND);
    settle(&mut h);
    let p = current(&h).subpaths[0].anchors[0].point;
    assert!(
        (p[0] - 150.0).abs() < 1.0 && (p[1] - 90.0).abs() < 1.0,
        "{p:?}"
    );
    assert_eq!(points(&h), 3);
}

#[test]
fn the_work_path_is_replaced_unless_it_is_saved() {
    let mut h = shape(DrawMode::Path);
    assert!(current(&h).work);
    let app = h.state_mut();
    let tab = &mut app.tabs[0];
    app.tools.pen.choose_none(tab);
    h.step();
    triangle(&mut h, (20.0, 20.0), (80.0, 20.0), (50.0, 80.0));
    let all = common::paths(&h);
    assert_eq!(all.len(), 1, "drawn over the old one");
    assert_eq!(all[0].subpaths.len(), 1);
    actions::save(h.state_mut(), 0, "Kept");
    let app = h.state_mut();
    app.tools.pen.choose_none(&mut app.tabs[0]);
    triangle(&mut h, (220.0, 20.0), (280.0, 20.0), (250.0, 80.0));
    let all = common::paths(&h);
    assert_eq!(all.len(), 2);
    assert_eq!(
        (all[0].name.as_str(), all[1].name.as_str()),
        ("Kept", "Work Path")
    );
}

#[test]
fn a_selection_becomes_a_work_path_and_back() {
    let mut h = with_document(600, 400);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (100.0, 100.0), (500.0, 300.0));
    actions::from_selection(h.state_mut(), 2.0);
    settle(&mut h);
    assert!(h.state().tab().unwrap().doc.selection.is_none());
    let path = current(&h);
    assert_eq!(path.subpaths[0].anchors.len(), 4);
    actions::select(h.state_mut(), &path, SelectOp::Replace, 0.0, true);
    let selection = h.state().tab().unwrap().doc.selection.clone().unwrap();
    assert_eq!((selection.get(300, 200), selection.get(50, 200)), (255, 0));
}

#[test]
fn stroking_uses_the_brush_and_the_mask_button_makes_a_vector_mask() {
    let mut h = shape(DrawMode::Path);
    let b = &mut h.state_mut().tools.options.brush;
    (b.size, b.hardness, b.opacity) = (20.0, 1.0, 1.0);
    let tab = h.state_mut().tab_mut().unwrap();
    tab.doc.active = tab.doc.root().first().copied();
    actions::stroke(h.state_mut(), StrokeWith::Brush, false);
    settle(&mut h);
    assert_eq!(pixel(&h, 300, 50), RED);
    assert_eq!(pixel(&h, 300, 45), RED, "as wide as the brush");
    assert_eq!(pixel(&h, 300, 150), WHITE, "only the line");
    let path = current(&h);
    actions::mask(h.state_mut(), &path);
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.active_layer().unwrap().props.vector_mask.is_some());
    assert_eq!(pixel(&h, 550, 350)[3], 0, "hidden outside the path");
}

#[test]
fn the_panel_lists_the_shape_path_and_a_click_below_chooses_none() {
    use photogon::workspace::layout::PanelId;
    let mut h = shape(DrawMode::Shape);
    common::only_panel(&mut h, PanelId::Paths);
    assert!(h.query_by_label("Shape 1 Shape Path").is_some());
    h.get_by_label("New path").click();
    h.run_steps(3);
    assert_eq!(current(&h).name, "Path 1");
    h.get_by_label("Shape 1 Shape Path").click();
    h.run_steps(3);
    assert_eq!(current(&h).name, "Shape 1 Shape Path");
    h.key_press(Key::Escape);
}
