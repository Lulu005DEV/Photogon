//! 0.3 Phase 6: the options of the selection tools, moving a marquee with
//! Space, the Select menu and Feather at the sides of the canvas.

#![allow(clippy::unwrap_used)]

mod common;

use common::layer_rows::picture;
use common::mouse::{hold_drag, let_go, move_to};
use common::{App, choose, click, drag, frames, run, screen, settle, type_into, with_document};
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton};
use egui_kittest::kittest::{NodeT, Queryable};
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::{IRect, select};

fn bounds(h: &App) -> Option<IRect> {
    select::bounds(&h.state().tab().unwrap().doc)
}

fn space(h: &mut App, pressed: bool) {
    h.input_mut().events.push(Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    h.step();
}

/// Draws from `a` to `b`, moves by `by` with Space held, then goes on to
/// the end by `more`.
fn with_space(h: &mut App, a: (f32, f32), b: (f32, f32), by: (f32, f32), more: (f32, f32)) {
    let at = |h: &App, x: f32, y: f32| screen(h, x, y);
    let (from, to) = (at(h, a.0, a.1), at(h, b.0, b.1));
    hold_drag(h, from, to, PointerButton::Primary, Modifiers::NONE);
    space(h, true);
    let moved = at(h, b.0 + by.0, b.1 + by.1);
    move_to(h, moved);
    space(h, false);
    let end = at(h, b.0 + by.0 + more.0, b.1 + by.1 + more.1);
    move_to(h, end);
    let_go(h, end, PointerButton::Primary);
}

#[test]
fn space_moves_a_marquee_while_it_is_drawn() {
    let mut h = with_document(640, 420);
    choose(&mut h, Tool::RectSelect);
    let before = h.state().tab().unwrap().view.center;
    with_space(
        &mut h,
        (100.0, 100.0),
        (200.0, 180.0),
        (150.0, 40.0),
        (0.0, 20.0),
    );
    assert_eq!(bounds(&h), Some(IRect::new(250, 140, 100, 100)));
    assert_eq!(h.state().tab().unwrap().view.center, before, "no panning");
}

#[test]
fn space_moves_a_shape_and_a_crop_box_too() {
    let mut h = with_document(640, 420);
    choose(&mut h, Tool::Rectangle);
    with_space(
        &mut h,
        (100.0, 100.0),
        (200.0, 180.0),
        (50.0, 0.0),
        (0.0, 0.0),
    );
    let doc = &h.state().tab().unwrap().doc;
    let shape = doc.active_layer().unwrap().pixel_bounds();
    assert_eq!(shape, IRect::new(150, 100, 100, 80));
    choose(&mut h, Tool::Crop);
    frames(&mut h);
    // The bottom right corner of the box, and then the whole box.
    with_space(
        &mut h,
        (640.0, 420.0),
        (400.0, 300.0),
        (60.0, 50.0),
        (0.0, 0.0),
    );
    let c = h.state().tools.crop.unwrap();
    assert_eq!(c.pixels(), IRect::new(60, 50, 400, 300));
}

#[test]
fn the_buttons_choose_what_a_new_shape_does() {
    let mut h = with_document(640, 420);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (100.0, 100.0), (300.0, 300.0));
    click(&mut h, "Add to Selection (Shift)");
    drag(&mut h, (400.0, 100.0), (500.0, 300.0));
    assert_eq!(bounds(&h), Some(IRect::new(100, 100, 400, 200)));
    click(&mut h, "Subtract from Selection (Alt)");
    drag(&mut h, (50.0, 50.0), (200.0, 350.0));
    assert_eq!(bounds(&h), Some(IRect::new(200, 100, 300, 200)));
    click(&mut h, "Intersect with Selection (Shift+Alt)");
    drag(&mut h, (250.0, 50.0), (450.0, 200.0));
    assert_eq!(bounds(&h), Some(IRect::new(250, 100, 200, 100)));
    click(&mut h, "New Selection");
    drag(&mut h, (10.0, 10.0), (40.0, 40.0));
    assert_eq!(bounds(&h), Some(IRect::new(10, 10, 30, 30)));
}

#[test]
fn width_and_height_swap_and_anti_alias_is_for_curves() {
    let mut h = with_document(640, 420);
    choose(&mut h, Tool::RectSelect);
    frames(&mut h);
    let off = |h: &App, label: &str| h.get_by_label(label).accesskit_node().is_disabled();
    assert!(off(&h, "Anti-alias"));
    assert!(off(&h, "Width"), "Normal has no size");
    choose(&mut h, Tool::EllipseSelect);
    frames(&mut h);
    assert!(!off(&h, "Anti-alias"));
    h.get_by_role_and_label(Role::ComboBox, "Style").click();
    frames(&mut h);
    click(&mut h, "Fixed Size");
    common::only_panels(&mut h, &[]);
    for (field, value) in [("Width", "120"), ("Height", "50")] {
        type_into(&mut h, field, value);
        h.key_press(Key::Enter);
        frames(&mut h);
    }
    click(&mut h, "Swap width and height");
    let size = h.state().tools.options.pick.fixed_size;
    assert_eq!(size, (50, 120));
    drag(&mut h, (200.0, 100.0), (200.0, 100.0));
    assert_eq!(bounds(&h), Some(IRect::new(200, 100, 50, 120)));
}

#[test]
fn quick_selection_starts_anew_then_adds_and_looks_at_one_layer() {
    let (mut h, _) = picture();
    choose(&mut h, Tool::QuickSelect);
    // Layer Three is red on nothing; under it the whole picture is red too.
    drag(&mut h, (430.0, 230.0), (460.0, 260.0));
    let one = bounds(&h).unwrap();
    let near = |a: i32, b: i32| (a - b).abs() <= 3;
    assert!(near(one.x, 400) && near(one.right(), 500), "{one:?}");
    run(&mut h, Command::Deselect);
    frames(&mut h);
    click(&mut h, "New Selection");
    click(&mut h, "Sample All Layers");
    drag(&mut h, (430.0, 230.0), (460.0, 260.0));
    let all = bounds(&h).unwrap();
    assert!(all.w > 250, "every red layer joins: {all:?}");
    // The next stroke adds; New starts over.
    let op = |h: &App| h.state().tools.options.pick.quick_op;
    assert_eq!(op(&h), select::SelectOp::Add);
    click(&mut h, "New Selection");
    drag(&mut h, (20.0, 390.0), (60.0, 400.0));
    let doc = &h.state().tab().unwrap().doc;
    let at = |x, y| doc.selection.as_ref().unwrap().get(x, y);
    assert_eq!((at(450, 250), at(40, 395)), (0, 255));
}

#[test]
fn the_select_menu_finds_isolates_and_deselects_layers() {
    let (mut h, [_, two, _]) = picture();
    h.state_mut().tab_mut().unwrap().doc.active = Some(two);
    h.state_mut().tab_mut().unwrap().chosen = vec![two];
    let rows = |h: &App| h.query_all_by_label_contains("Row of ").count();
    assert_eq!(rows(&h), 4);
    h.get_by_label("Select").click();
    frames(&mut h);
    h.get_by_label("Isolate Layers").click();
    frames(&mut h);
    assert_eq!(rows(&h), 1);
    run(&mut h, Command::IsolateLayers);
    frames(&mut h);
    assert_eq!(rows(&h), 4);
    // Ctrl+Alt+Shift+F goes to the search field, ready to type.
    let held = Modifiers {
        alt: true,
        shift: true,
        ctrl: true,
        command: true,
        ..Modifiers::NONE
    };
    h.key_press_modifiers(held, Key::F);
    frames(&mut h);
    h.input_mut().events.push(Event::Text("thr".into()));
    frames(&mut h);
    assert_eq!(rows(&h), 1);
    run(&mut h, Command::DeselectLayers);
    assert!(h.state().tab().unwrap().doc.active.is_none());
    assert!(h.state().tab().unwrap().targets().is_empty());
}

#[test]
fn modify_has_its_five_and_the_layer_loads_as_a_selection() {
    let (mut h, _) = picture();
    // The task bar has a "Modify selection" of its own.
    h.state_mut().settings.look.task_bar = false;
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (100.0, 100.0), (300.0, 300.0));
    h.get_by_label("Select").click();
    frames(&mut h);
    h.get_by_label_contains("Modify").hover();
    h.run_steps(30);
    for name in ["Border…", "Smooth…", "Expand…", "Contract…"] {
        assert_eq!(h.query_all_by_label(name).count(), 1, "{name}");
    }
    assert!(h.query_by_label_contains("Feather…").is_some());
    h.get_by_label("Load Layer Transparency").click();
    settle(&mut h);
    assert_eq!(bounds(&h), Some(IRect::new(400, 200, 100, 100)));
}

#[test]
fn feather_softens_the_sides_of_the_canvas_only_when_asked() {
    let mut h = with_document(640, 420);
    let at = |h: &App, x: i32| {
        let doc = &h.state().tab().unwrap().doc;
        doc.selection.as_ref().unwrap().get(x, 200)
    };
    let left_half = |h: &mut App| {
        choose(h, Tool::RectSelect);
        run(h, Command::Deselect);
        drag(h, (0.0, 0.0), (300.0, 420.0));
    };
    left_half(&mut h);
    run(&mut h, Command::Feather);
    click(&mut h, "OK");
    settle(&mut h);
    assert_eq!(at(&h, 0), 255, "the side of the picture stays hard");
    assert!((100..=156).contains(&at(&h, 300)));
    left_half(&mut h);
    run(&mut h, Command::Feather);
    click(&mut h, "Apply effect at canvas bounds");
    click(&mut h, "OK");
    settle(&mut h);
    assert!((100..=160).contains(&at(&h, 0)), "{}", at(&h, 0));
    assert_eq!(at(&h, 100), 255);
}
