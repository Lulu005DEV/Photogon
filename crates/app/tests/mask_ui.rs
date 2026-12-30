//! Quick Mask, the mask controls, dragging masks, and filters on masks.

#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon::workspace::layout::PanelId;
use photogon_core::LayerId;
use photogon_core::doc::{Anchor, MaskStart, PenPath, SubPath, add_mask};

const WHITE: [u8; 4] = [255; 4];

fn selected(h: &App, x: i32, y: i32) -> u8 {
    let doc = &h.state().tab().unwrap().doc;
    doc.selection.as_ref().map_or(0, |s| s.get(x, y))
}

fn quick_mask_on(h: &App) -> bool {
    h.state().tab().unwrap().proof.aids.quick_mask
}

#[test]
fn q_turns_quick_mask_on_and_off_and_paints_the_selection() {
    let mut h = with_document(200, 200);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (50.0, 50.0), (150.0, 150.0));
    h.key_press(Key::Q);
    settle(&mut h);
    assert!(quick_mask_on(&h));
    // Black protects: a stroke across the middle removes it from the selection.
    h.state_mut().tools.options.brush.size = 20.0;
    choose(&mut h, Tool::Brush);
    drag(&mut h, (60.0, 100.0), (140.0, 100.0));
    assert_eq!((selected(&h, 100, 100), selected(&h, 100, 60)), (0, 255));
    // White selects: painting it back restores the selection.
    h.state_mut().foreground = [255; 4];
    drag(&mut h, (60.0, 100.0), (140.0, 100.0));
    assert_eq!(selected(&h, 100, 100), 255);
    // The picture itself was never painted.
    assert_eq!(pixel(&h, 100, 100), WHITE);
    h.key_press(Key::Q);
    settle(&mut h);
    assert!(!quick_mask_on(&h));
    assert_eq!(selected(&h, 100, 100), 255);
}

#[test]
fn quick_mask_with_no_selection_starts_from_everything_selected() {
    let mut h = with_document(200, 200);
    run_command(&mut h, Command::QuickMask);
    h.state_mut().tools.options.brush.size = 30.0;
    choose(&mut h, Tool::Brush);
    drag(&mut h, (60.0, 100.0), (140.0, 100.0));
    run_command(&mut h, Command::QuickMask);
    assert_eq!((selected(&h, 100, 100), selected(&h, 100, 30)), (0, 255));
    // One undo takes the stroke back: no selection means everything.
    run_command(&mut h, Command::Undo);
    assert!(h.state().tab().unwrap().doc.selection.is_none());
}

#[test]
fn leaving_quick_mask_untouched_leaves_no_selection() {
    let mut h = with_document(100, 100);
    run_command(&mut h, Command::QuickMask);
    run_command(&mut h, Command::QuickMask);
    assert!(h.state().tab().unwrap().doc.selection.is_none());
    assert!(!h.state().tab().unwrap().history.can_undo());
}

/// A two-layer document: the top layer has a mask that hides its left half.
fn masked() -> (App, LayerId) {
    let mut h = with_document(100, 100);
    run_command(&mut h, Command::NewLayer);
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    tab.edit("mask", |doc| add_mask(doc, id, MaskStart::RevealAll));
    tab.mask_of = Some(id);
    (h, id)
}

fn props(h: &App, id: LayerId) -> (f32, f32, bool) {
    let p = &h.state().tab().unwrap().doc.layer(id).unwrap().props;
    (p.mask_density, p.mask_feather, p.mask_unlinked)
}

#[test]
fn the_mask_controls_set_density_and_feather_with_undo() {
    let (mut h, id) = masked();
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::Slider, "Density")
        .set_value_accesskit(40.0);
    settle(&mut h);
    h.get_by_role_and_label(egui::Role::Slider, "Feather")
        .set_value_accesskit(6.0);
    settle(&mut h);
    let (density, feather, _) = props(&h, id);
    assert!((density - 0.4).abs() < 0.01, "{density}");
    assert!((feather - 6.0).abs() < 0.1, "{feather}");
    run_command(&mut h, Command::Undo);
    run_command(&mut h, Command::Undo);
    assert_eq!((props(&h, id).0, props(&h, id).1), (1.0, 0.0));
}

#[test]
fn unlinking_and_the_red_overlay_are_checkboxes() {
    let (mut h, id) = masked();
    common::only_panel(&mut h, PanelId::Properties);
    settle(&mut h);
    h.get_by_label("Linked to layer").click();
    settle(&mut h);
    assert!(props(&h, id).2, "unlinked");
    run_command(&mut h, Command::Undo);
    assert!(!props(&h, id).2, "undo links it again");
    h.get_by_label("Red overlay").click();
    settle(&mut h);
    assert_eq!(h.state().tab().unwrap().proof.aids.mask_overlay, Some(id));
    run_command(&mut h, Command::MaskOverlay);
    assert_eq!(h.state().tab().unwrap().proof.aids.mask_overlay, None);
}

#[test]
fn a_mask_can_be_moved_and_copied_to_the_layer_below() {
    let (mut h, id) = masked();
    let below = h.state().tab().unwrap().doc.below(id).unwrap();
    run_command(&mut h, Command::MaskCopyDown);
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.layer(id).unwrap().mask.is_some() && doc.layer(below).unwrap().mask.is_some());
    // The lower layer is active now and has a layer below it: it cannot move.
    assert_eq!(doc.active, Some(below));
    assert!(!Command::MaskMoveDown.enabled(h.state()));
    run_command(&mut h, Command::Undo);
    assert!(
        h.state()
            .tab()
            .unwrap()
            .doc
            .layer(below)
            .unwrap()
            .mask
            .is_none()
    );
}

#[test]
fn a_path_becomes_a_mask_from_the_command() {
    let mut h = with_document(100, 100);
    let corner = |x, y| Anchor::corner([x, y]);
    let path = PenPath {
        name: "Path 1".into(),
        subpaths: vec![SubPath {
            anchors: vec![
                corner(20.0, 20.0),
                corner(70.0, 20.0),
                corner(70.0, 70.0),
                corner(20.0, 70.0),
            ],
            closed: true,
            op: None,
        }],
        ..PenPath::default()
    };
    assert!(!Command::MaskFromPath.enabled(h.state()), "no path yet");
    h.state_mut().tab_mut().unwrap().doc.paths.push(path);
    assert!(Command::MaskFromPath.enabled(h.state()));
    run_command(&mut h, Command::MaskFromPath);
    let doc = &h.state().tab().unwrap().doc;
    let mask = doc.active_layer().unwrap().mask.as_ref().unwrap();
    assert_eq!((mask.get(40, 40), mask.get(5, 5)), (255, 0));
    // The masked layer is the background: outside the path nothing is left.
    assert_eq!(pixel(&h, 40, 40), WHITE);
    assert_eq!(pixel(&h, 5, 5)[3], 0);
}

#[test]
fn filters_run_on_the_mask_and_leave_the_pixels_alone() {
    let (mut h, id) = masked();
    // A hard edge in the mask: left half hidden.
    h.state_mut().tab_mut().unwrap().edit("edge", |doc| {
        let mut plane = photogon_core::Plane::new(255);
        plane.write_rect(photogon_core::IRect::new(0, 0, 50, 100), &vec![0; 5000]);
        doc.layer_mut(id).unwrap().mask = Some(plane);
    });
    let edge = |h: &App| {
        h.state()
            .tab()
            .unwrap()
            .doc
            .layer(id)
            .unwrap()
            .mask
            .as_ref()
            .unwrap()
            .get(50, 50)
    };
    assert_eq!(edge(&h), 255);
    run_command(&mut h, Command::GaussianBlur);
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    let (a, b) = (
        edge(&h),
        h.state()
            .tab()
            .unwrap()
            .doc
            .layer(id)
            .unwrap()
            .mask
            .as_ref()
            .unwrap()
            .get(49, 50),
    );
    assert!(a < 255 && b > 0 && a > b, "blurred edge {a} {b}");
    assert_eq!(pixel(&h, 80, 50), WHITE);
    // Undo puts the hard edge back.
    run_command(&mut h, Command::Undo);
    assert_eq!(edge(&h), 255);
}
