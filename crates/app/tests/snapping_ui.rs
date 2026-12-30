//! Snapping through the tools: marquees, shapes, slices, the measuring tools,
//! the grid, the Move tool and smart guides.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, run, settle, with_block, with_document};
use egui::Event;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::IRect;
use photogon_core::doc::Guide;

fn add_guide(h: &mut App, guide: Guide) {
    h.state_mut()
        .tab_mut()
        .unwrap()
        .edit("New Guide", |doc| doc.extras.marks.add_guide(guide));
    h.step();
}

#[test]
fn a_marquee_snaps_to_a_guide_when_close_and_not_when_far() {
    let mut h = with_document(200, 150);
    add_guide(&mut h, Guide::vertical(100.0));
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (30.0, 30.0), (104.0, 80.0));
    let b = photogon_core::select::bounds(&h.state().tab().unwrap().doc).unwrap();
    assert_eq!((b.x, b.right()), (30, 100), "{b:?}");
    run(&mut h, Command::Deselect);
    drag(&mut h, (30.0, 30.0), (130.0, 80.0));
    let b = photogon_core::select::bounds(&h.state().tab().unwrap().doc).unwrap();
    assert_eq!(b.right(), 130, "{b:?}");
}

#[test]
fn snap_off_and_hidden_guides_leave_the_pointer_alone() {
    let mut h = with_document(200, 150);
    add_guide(&mut h, Guide::vertical(100.0));
    choose(&mut h, Tool::RectSelect);
    run(&mut h, Command::SnapOn);
    drag(&mut h, (30.0, 30.0), (104.0, 80.0));
    let b = photogon_core::select::bounds(&h.state().tab().unwrap().doc).unwrap();
    assert_eq!(b.right(), 104);
    run(&mut h, Command::SnapOn);
    run(&mut h, Command::ViewGuides);
    run(&mut h, Command::Deselect);
    drag(&mut h, (30.0, 30.0), (104.0, 80.0));
    let b = photogon_core::select::bounds(&h.state().tab().unwrap().doc).unwrap();
    assert_eq!(b.right(), 104, "a hidden guide does not snap");
}

#[test]
fn the_grid_snaps_when_it_is_shown() {
    let mut h = with_document(200, 150);
    choose(&mut h, Tool::RectSelect);
    // Grid lines every 64 / 4 = 16 pixels, but only while the grid is shown.
    drag(&mut h, (21.0, 21.0), (70.0, 60.0));
    let b = photogon_core::select::bounds(&h.state().tab().unwrap().doc).unwrap();
    assert_eq!((b.x, b.y), (21, 21));
    run(&mut h, Command::Deselect);
    run(&mut h, Command::ViewGrid);
    drag(&mut h, (21.0, 21.0), (70.0, 60.0));
    let b = photogon_core::select::bounds(&h.state().tab().unwrap().doc).unwrap();
    assert_eq!((b.x, b.y, b.right(), b.bottom()), (16, 16, 64, 64), "{b:?}");
}

#[test]
fn shapes_slices_and_ellipse_marquees_snap_too() {
    for tool in [Tool::Rectangle, Tool::Slice, Tool::EllipseSelect] {
        let mut h = with_document(200, 150);
        add_guide(&mut h, Guide::vertical(100.0));
        choose(&mut h, tool);
        drag(&mut h, (30.0, 30.0), (104.0, 80.0));
        let tab = h.state().tab().unwrap();
        let right = match tool {
            Tool::Slice => tab.doc.extras.marks.slices[0].rect.right(),
            Tool::Rectangle => {
                let id = tab.doc.active.unwrap();
                tab.doc.content_bounds(id).right()
            }
            _ => photogon_core::select::bounds(&tab.doc).unwrap().right(),
        };
        assert!((right - 100).abs() <= 1, "{tool:?} ended at {right}");
    }
}

#[test]
fn the_measuring_tools_place_their_points_on_the_guide() {
    let mut h = with_document(200, 150);
    add_guide(&mut h, Guide::vertical(100.0));
    choose(&mut h, Tool::Count);
    drag(&mut h, (103.0, 50.0), (103.0, 50.0));
    assert_eq!(h.state().tab().unwrap().doc.extras.marks.counts[0].0, 100);
    choose(&mut h, Tool::Ruler);
    drag(&mut h, (20.0, 20.0), (102.0, 90.0));
    let ruler = h.state().tab().unwrap().doc.extras.marks.ruler.unwrap();
    assert!((ruler.to.0 - 100.0).abs() < 0.01, "{ruler:?}");
}

#[test]
fn the_move_tool_lines_the_edge_of_what_it_carries_up_with_a_guide() {
    let mut h = with_block();
    add_guide(&mut h, Guide::vertical(150.0));
    choose(&mut h, Tool::Move);
    // The block spans 40..120; a 28 pixel move ends at 148, two short.
    drag(&mut h, (80.0, 60.0), (108.0, 60.0));
    let tab = h.state().tab().unwrap();
    let b = tab.doc.content_bounds(tab.doc.active.unwrap());
    assert_eq!(b.right(), 150, "{b:?}");
    assert_eq!(b.w, 80);
}

#[test]
fn smart_guides_pull_a_layer_onto_another_and_draw_a_line_while_you_hold_it() {
    let mut h = with_block();
    h.state_mut().tab_mut().unwrap().edit("Add square", |doc| {
        let mut square = photogon_core::Layer::raster(doc.allocate_id(), "square");
        square.write_canvas8(IRect::new(150, 100, 30, 30), &vec![common::RED; 900]);
        doc.insert_above_active(square);
    });
    run(&mut h, Command::SmartGuides);
    choose(&mut h, Tool::Move);
    // Press on the square, then move it 5 up: its top (95) is 5 below the block's
    // bottom (90).
    let a = common::screen(&h, 165.0, 115.0);
    let b = common::screen(&h, 165.0, 110.0);
    h.input_mut().events.push(Event::PointerMoved(a));
    h.step();
    common::button(&mut h, a, true);
    h.step();
    for i in 1..=4 {
        let p = a + (b - a) * (i as f32 / 4.0);
        h.input_mut().events.push(Event::PointerMoved(p));
        h.step();
    }
    assert!(
        !h.state().workspace.snap.smart.is_empty(),
        "an alignment line is drawn while the layer is held"
    );
    common::button(&mut h, b, false);
    settle(&mut h);
    let tab = h.state().tab().unwrap();
    let b = tab.doc.content_bounds(tab.doc.active.unwrap());
    assert_eq!(b.y, 90, "pulled onto the bottom edge of the block: {b:?}");
    assert!(
        h.state().workspace.snap.smart.is_empty(),
        "the lines go on release"
    );
}

#[test]
fn preferences_offer_the_grid_and_the_ruler_unit() {
    let mut h = with_document(200, 150);
    h.state_mut()
        .open_preferences(photogon::dialogs::PrefsPage::Guides);
    settle(&mut h);
    let _ = h.get_by_label("Gridline every");
    let _ = h.get_by_label("Subdivisions");
    h.state_mut()
        .open_preferences(photogon::dialogs::PrefsPage::Units);
    settle(&mut h);
    let _ = h.get_by_role_and_label(egui::Role::ComboBox, "Ruler units");
    h.state_mut().settings.guides.grid.spacing = 40.0;
    assert_eq!(h.state().settings.guides.grid.step(), 10.0);
}
