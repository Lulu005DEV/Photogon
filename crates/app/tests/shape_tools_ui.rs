//! Triangle, Star, Custom Shape, shape combining and the shape properties.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::LayerKind;
use photogon_core::doc::CombineOp;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255; 4];

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

fn shape_layers(h: &App) -> usize {
    let doc = &h.state().tab().unwrap().doc;
    doc.rows()
        .iter()
        .filter(|r| {
            matches!(
                doc.layer(r.id).map(|l| &l.props.kind),
                Some(LayerKind::Shape(_))
            )
        })
        .count()
}

fn pick(h: &mut App, tool: Tool) {
    h.state_mut().foreground = BLACK;
    choose(h, tool);
}

#[test]
fn a_triangle_points_up_inside_the_dragged_box() {
    let mut h = with_document(200, 200);
    pick(&mut h, Tool::Triangle);
    drag(&mut h, (20.0, 20.0), (120.0, 120.0));
    assert_eq!(pixel(&h, 70, 100), BLACK, "wide part, near the base");
    assert_eq!(pixel(&h, 24, 30), WHITE, "the top corners are empty");
    assert_eq!(pixel(&h, 116, 30), WHITE);
    assert_eq!(pixel(&h, 70, 30), BLACK, "the point is at the top middle");
}

#[test]
fn a_star_has_points_and_a_hollow_between_them() {
    let mut h = with_document(200, 200);
    h.state_mut().tools.options.shape.star_ratio = 0.5;
    pick(&mut h, Tool::Polygon);
    drag(&mut h, (20.0, 20.0), (120.0, 120.0));
    assert_eq!(pixel(&h, 70, 70), BLACK, "the middle is filled");
    assert_eq!(pixel(&h, 22, 22), WHITE, "the corner of the box is empty");
    let doc = &h.state().tab().unwrap().doc;
    assert!(matches!(
        doc.active_layer().unwrap().props.kind,
        LayerKind::Shape(_)
    ));
}

#[test]
fn a_custom_shape_from_the_library_is_drawn() {
    let mut h = with_document(200, 200);
    h.state_mut().tools.options.shape.custom = "Cross".into();
    pick(&mut h, Tool::CustomShape);
    drag(&mut h, (20.0, 20.0), (120.0, 120.0));
    assert_eq!(pixel(&h, 70, 70), BLACK);
    assert_eq!(pixel(&h, 22, 22), WHITE, "a cross leaves the corners empty");
}

#[test]
fn a_shape_drawn_in_one_drag_is_one_undo_step() {
    let mut h = with_document(200, 200);
    pick(&mut h, Tool::Polygon);
    let before = steps(&h);
    drag(&mut h, (20.0, 20.0), (120.0, 120.0));
    assert_eq!(steps(&h), before + 1);
    run_command(&mut h, Command::Undo);
    assert_eq!(shape_layers(&h), 0);
}

#[test]
fn combine_mode_adds_to_and_cuts_from_the_active_shape() {
    let mut h = with_document(300, 200);
    pick(&mut h, Tool::Rectangle);
    drag(&mut h, (20.0, 20.0), (120.0, 120.0));
    h.state_mut().tools.options.shape.combine = Some(CombineOp::Add);
    drag(&mut h, (100.0, 20.0), (220.0, 120.0));
    assert_eq!(shape_layers(&h), 1, "the second box joined the first layer");
    assert_eq!(pixel(&h, 180, 60), BLACK);
    assert_eq!(pixel(&h, 60, 60), BLACK);

    h.state_mut().tools.options.shape.combine = Some(CombineOp::Subtract);
    drag(&mut h, (80.0, 40.0), (140.0, 100.0));
    assert_eq!(pixel(&h, 110, 70), WHITE, "the overlap was cut out");
    assert_eq!(pixel(&h, 40, 70), BLACK);
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 110, 70), BLACK, "one undo restores the cut");
}

#[test]
fn layer_shape_commands_merge_two_shape_layers_in_one_step() {
    let mut h = with_document(300, 200);
    pick(&mut h, Tool::Rectangle);
    drag(&mut h, (20.0, 20.0), (120.0, 120.0));
    drag(&mut h, (80.0, 20.0), (180.0, 120.0));
    assert_eq!(shape_layers(&h), 2);
    assert!(Command::ShapeSubtract.enabled(h.state()));
    let before = steps(&h);
    run_command(&mut h, Command::ShapeSubtract);
    assert_eq!(shape_layers(&h), 1);
    assert_eq!(steps(&h), before + 1);
    assert_eq!(pixel(&h, 40, 60), BLACK, "the lower shape stays");
    assert_eq!(pixel(&h, 100, 60), WHITE, "the overlap is cut out");
    assert_eq!(pixel(&h, 160, 60), WHITE, "the cutter itself is gone");
    run_command(&mut h, Command::Undo);
    assert_eq!(shape_layers(&h), 2);
}

#[test]
fn the_combine_commands_wait_for_two_shape_layers() {
    let mut h = with_document(200, 200);
    for c in [
        Command::ShapeAdd,
        Command::ShapeIntersect,
        Command::ShapeExclude,
    ] {
        assert!(!c.enabled(h.state()));
    }
    pick(&mut h, Tool::Ellipse);
    drag(&mut h, (20.0, 20.0), (100.0, 100.0));
    assert!(
        !Command::ShapeAdd.enabled(h.state()),
        "only one shape layer"
    );
}

#[test]
fn the_properties_panel_gives_each_corner_its_own_radius() {
    use photogon_core::doc::ShapeKind;
    let mut h = with_document(200, 200);
    pick(&mut h, Tool::Rectangle);
    drag(&mut h, (20.0, 20.0), (120.0, 120.0));
    assert_eq!(pixel(&h, 21, 21), BLACK, "square corner to begin with");
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Properties);
    h.get_by_label("Link the corner radii").scroll_to_me();
    h.get_by_label("Link the corner radii").click();
    h.run();
    let kind = |h: &App| match &h
        .state()
        .tab()
        .unwrap()
        .doc
        .active_layer()
        .unwrap()
        .props
        .kind
    {
        LayerKind::Shape(s) => s.kind.clone(),
        _ => panic!("not a shape layer"),
    };
    assert!(matches!(kind(&h), ShapeKind::Rectangle { .. }));
    let corner = h.get_by_label("Top left corner radius");
    corner.scroll_to_me();
    corner.click();
    h.run();
    let edit = h.get_by_label("Top left corner radius");
    edit.focus();
    edit.type_text("60");
    h.key_press(egui::Key::Enter);
    common::settle(&mut h);
    let ShapeKind::RoundedRect { radii } = kind(&h) else {
        panic!("not rounded")
    };
    assert_eq!(radii[0], 60.0);
    assert_eq!(radii[2], 0.0, "the other corners stay square");
    assert_eq!(pixel(&h, 21, 21), WHITE, "the top left corner is round now");
    assert_eq!(
        pixel(&h, 119, 119),
        BLACK,
        "the bottom right is still square"
    );
}
