//! Shapes that stay live: handles, corner radii, numbers, modes and the
//! Create dialog.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, type_into, with_document};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon::tools::shape_options::DrawMode;
use photogon_core::LayerKind;
use photogon_core::doc::{CombineOp, ShapeKind, ShapeSpec};

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

fn spec(h: &App) -> ShapeSpec {
    let doc = &h.state().tab().unwrap().doc;
    match &doc.active_layer().unwrap().props.kind {
        LayerKind::Shape(s) => (**s).clone(),
        _ => panic!("the active layer is not a shape"),
    }
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

fn drawn(tool: Tool) -> App {
    let mut h = with_document(600, 400);
    h.state_mut().foreground = BLACK;
    choose(&mut h, tool);
    drag(&mut h, (100.0, 100.0), (400.0, 300.0));
    h
}

#[test]
fn a_corner_handle_resizes_and_the_radius_stays() {
    let mut h = with_document(600, 400);
    h.state_mut().tools.options.shape.radius = 20.0;
    choose(&mut h, Tool::Rectangle);
    drag(&mut h, (100.0, 100.0), (400.0, 300.0));
    let before = steps(&h);
    drag(&mut h, (400.0, 300.0), (500.0, 340.0));
    let s = spec(&h);
    assert_eq!((s.width, s.height), (400.0, 240.0));
    assert_eq!(s.kind, ShapeKind::Rectangle { radius: 20.0 });
    assert_eq!(steps(&h), before + 1, "one step, and no new layer");
    assert_eq!(pixel(&h, 480, 320), BLACK);
}

#[test]
fn a_radius_handle_rounds_all_corners_and_alt_only_one() {
    let mut h = drawn(Tool::Rectangle);
    let scale = h.state().tab().unwrap().view.scale();
    let inset = 14.0 / scale;
    let at = (100.0 + inset, 100.0 + inset);
    drag(&mut h, at, (at.0 + 40.0, at.1 + 40.0));
    let ShapeKind::Rectangle { radius } = spec(&h).kind else {
        panic!("all four alike");
    };
    assert!((radius - 40.0).abs() < 1.5, "{radius}");
    assert_eq!(pixel(&h, 102, 102), WHITE, "the corner is round");
    let from = common::screen(&h, 100.0 + radius, 100.0 + radius);
    let to = common::screen(&h, 100.0, 100.0);
    let alt = egui::Modifiers::ALT;
    common::mouse::drag_with(&mut h, from, to, alt);
    settle(&mut h);
    let ShapeKind::RoundedRect { radii } = spec(&h).kind else {
        panic!("one of its own now: {:?}", spec(&h).kind);
    };
    assert!(
        radii[0] < 1.0 && (radii[2] - radius).abs() < 0.1,
        "{radii:?}"
    );
}

#[test]
fn a_click_asks_for_the_size() {
    let mut h = with_document(600, 400);
    choose(&mut h, Tool::Ellipse);
    drag(&mut h, (50.0, 60.0), (50.0, 60.0));
    h.run_steps(3);
    type_into(&mut h, "Width", "120");
    type_into(&mut h, "Height", "80");
    h.get_by_label("OK").click();
    settle(&mut h);
    let s = spec(&h);
    assert_eq!(s.kind, ShapeKind::Ellipse);
    assert_eq!((s.width, s.height), (120.0, 80.0));
    assert_eq!((s.transform[4], s.transform[5]), (50.0, 60.0));
}

#[test]
fn properties_size_a_shape_by_number_and_turn_it() {
    use photogon::workspace::layout::PanelId;
    let mut h = drawn(Tool::Rectangle);
    choose(&mut h, Tool::Move);
    common::only_panel(&mut h, PanelId::Properties);
    type_into(&mut h, "W", "150");
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(spec(&h).width, 150.0);
    assert_eq!(spec(&h).transform[4], 100.0, "the left edge stays");
    type_into(&mut h, "Angle", "90");
    h.key_press(Key::Enter);
    settle(&mut h);
    let s = spec(&h);
    assert!((s.transform[1] - 1.0).abs() < 1e-6, "{:?}", s.transform);
    assert_eq!(s.width, 150.0);
}

#[test]
fn path_mode_draws_into_the_work_path_and_parts_can_be_cut_out() {
    let mut h = with_document(600, 400);
    h.state_mut().tools.options.shape.mode = DrawMode::Path;
    choose(&mut h, Tool::Rectangle);
    drag(&mut h, (100.0, 100.0), (300.0, 300.0));
    let paths = common::paths(&h);
    assert_eq!((paths.len(), paths[0].name.as_str()), (1, "Work Path"));
    h.state_mut().tools.options.shape.path_op = CombineOp::Subtract;
    drag(&mut h, (200.0, 100.0), (400.0, 300.0));
    let paths = common::paths(&h);
    assert_eq!(paths[0].subpaths.len(), 2);
    assert_eq!(paths[0].subpaths[1].op, Some(CombineOp::Subtract));
    h.state_mut().foreground = [255, 0, 0, 255];
    photogon::tools::path_actions::fill(h.state_mut());
    settle(&mut h);
    assert_eq!(pixel(&h, 150, 200), [255, 0, 0, 255]);
    assert_eq!(pixel(&h, 250, 200), WHITE, "cut out");
}

#[test]
fn pixels_mode_paints_on_the_layer_itself() {
    let mut h = with_document(600, 400);
    h.state_mut().tools.options.shape.mode = DrawMode::Pixels;
    choose(&mut h, Tool::Ellipse);
    let layers = h.state().tab().unwrap().doc.rows().len();
    let before = steps(&h);
    drag(&mut h, (100.0, 100.0), (300.0, 300.0));
    assert_eq!(h.state().tab().unwrap().doc.rows().len(), layers);
    assert_eq!(steps(&h), before + 1);
    assert_eq!(pixel(&h, 200, 200), BLACK);
    assert_eq!(pixel(&h, 104, 104), WHITE);
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 200, 200), WHITE);
}

#[test]
fn a_line_can_have_arrowheads_and_its_ends_move() {
    let mut h = with_document(600, 400);
    h.state_mut().foreground = BLACK;
    let o = &mut h.state_mut().tools.options.shape;
    (o.arrows.end, o.stroke_width) = (true, 8.0);
    choose(&mut h, Tool::Line);
    drag(&mut h, (100.0, 200.0), (400.0, 200.0));
    assert!(matches!(spec(&h).kind, ShapeKind::Arrow { .. }));
    assert_eq!(pixel(&h, 325, 214), BLACK, "the head is wider");
    drag(&mut h, (400.0, 200.0), (400.0, 100.0));
    let s = spec(&h);
    assert_eq!((s.width, s.height), (300.0, -100.0));
}

#[test]
fn path_selection_moves_one_part_of_a_combined_shape() {
    let mut h = drawn(Tool::Rectangle);
    h.state_mut().tools.options.shape.combine = Some(CombineOp::Add);
    drag(&mut h, (450.0, 100.0), (550.0, 200.0));
    assert_eq!(pixel(&h, 500, 150), BLACK);
    choose(&mut h, Tool::PathSelect);
    drag(&mut h, (500.0, 150.0), (500.0, 300.0));
    assert_eq!(pixel(&h, 500, 120), WHITE);
    assert_eq!(pixel(&h, 500, 340), BLACK);
    assert_eq!(pixel(&h, 200, 200), BLACK, "the other part stayed");
    let ShapeKind::Combined { parts } = spec(&h).kind else {
        panic!("still combined");
    };
    assert!(matches!(parts[1].kind, ShapeKind::Rectangle { .. }));
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    assert_eq!(pixel(&h, 550, 300), BLACK, "nudged by one");
}

#[test]
fn each_tool_of_the_group_draws_its_own_shape() {
    for (tool, name) in [
        (Tool::Rectangle, "Rectangle 1"),
        (Tool::Triangle, "Triangle 1"),
        (Tool::Polygon, "Polygon 1"),
        (Tool::CustomShape, "Custom Shape 1"),
    ] {
        let h = drawn(tool);
        let doc = &h.state().tab().unwrap().doc;
        assert_eq!(doc.active_layer().unwrap().props.name, name);
    }
    let h = drawn(Tool::Polygon);
    assert!(matches!(spec(&h).kind, ShapeKind::Polygon { sides: 5, .. }));
}
