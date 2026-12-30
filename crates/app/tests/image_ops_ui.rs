//! Rotate Canvas (Arbitrary), Trim, Reveal All, Content-Aware Scale and
//! Rotate View, through the dialogs, the tool and the canvas.

#![allow(clippy::unwrap_used)]

mod common;

use common::{
    App, RED, choose, drag, harness, pixel, run, settle, steps, with_block, with_document,
};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::{Document, IRect};

fn size(h: &App) -> (u32, u32) {
    let doc = &h.state().tab().unwrap().doc;
    (doc.width, doc.height)
}

fn ok(h: &mut App) {
    h.get_by_label("OK").click();
    settle(h);
}

#[test]
fn rotating_the_canvas_by_an_angle_grows_it_in_one_step() {
    let mut h = with_document(200, 100);
    run(&mut h, Command::RotateCanvasAny);
    assert!(h.state().dialog.is_some());
    ok(&mut h);
    let (w, hh) = size(&h);
    assert!(
        w > 200 && hh > 100,
        "a 15° turn needs more room: {w} × {hh}"
    );
    assert_eq!(steps(&h), 1);
    run(&mut h, Command::Undo);
    assert_eq!(size(&h), (200, 100));
}

#[test]
fn trim_crops_to_what_is_drawn() {
    let mut h = with_block();
    run(&mut h, Command::TrimImage);
    ok(&mut h);
    assert_eq!(size(&h), (80, 60));
    assert_eq!(pixel(&h, 5, 5), RED);
    assert_eq!(steps(&h), 1);
    run(&mut h, Command::Undo);
    assert_eq!(size(&h), (200, 150));
}

#[test]
fn reveal_all_grows_the_canvas_to_hidden_pixels() {
    let mut h = harness();
    let mut doc = Document::new(100, 100, Some([255; 4]));
    // Part of the picture hangs over the right edge of the canvas.
    doc.active_layer_mut()
        .unwrap()
        .write_canvas8(IRect::new(80, 40, 60, 20), &vec![RED; 1200]);
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    run(&mut h, Command::RevealAll);
    assert_eq!(size(&h), (140, 100));
    assert_eq!(steps(&h), 1);
    run(&mut h, Command::Undo);
    assert_eq!(size(&h), (100, 100));
}

#[test]
fn content_aware_scale_narrows_a_layer_in_one_step() {
    let mut h = with_block();
    assert!(Command::ContentAwareScale.enabled(h.state()));
    run(&mut h, Command::ContentAwareScale);
    let s = h.state_mut().transform.as_mut().unwrap();
    assert!(s.carve.is_some());
    s.params.scale.x = 0.5;
    h.step();
    h.key_press(Key::Enter);
    settle(&mut h);
    let layer = h.state().tab().unwrap().doc.active_layer().unwrap();
    let bounds = layer.pixel_bounds();
    assert_eq!((bounds.w, bounds.h), (40, 60));
    assert_eq!(steps(&h), 1);
    assert!(h.state().transform.is_none());
}

#[test]
fn the_r_key_turns_the_view_and_the_picture_is_hit_where_it_looks() {
    let mut h = with_document(200, 150);
    h.key_press(Key::R);
    settle(&mut h);
    assert_eq!(h.state().tools.current, Tool::RotateView);
    assert!(!Command::ViewResetRotation.enabled(h.state()));
    // A quarter turn, dragged about the middle of the canvas area.
    drag(&mut h, (180.0, 75.0), (100.0, 155.0));
    let angle = h.state().tab().unwrap().view.angle;
    assert!(
        (angle - std::f32::consts::FRAC_PI_2).abs() < 0.15,
        "angle {angle}"
    );
    assert!(Command::ViewResetRotation.enabled(h.state()));
    assert_eq!(steps(&h), 0, "the picture itself is not changed");

    // Drawing on the turned canvas lands on the document pixels aimed at.
    h.state_mut().foreground = [10, 200, 30, 255];
    choose(&mut h, Tool::Rectangle);
    drag(&mut h, (20.0, 20.0), (60.0, 60.0));
    assert_eq!(pixel(&h, 40, 40), [10, 200, 30, 255]);
    assert_eq!(pixel(&h, 100, 40), [255; 4]);
    run(&mut h, Command::ViewResetRotation);
    assert_eq!(h.state().tab().unwrap().view.angle, 0.0);
}

#[test]
fn the_blur_group_moved_to_n_for_rotate_view() {
    let mut h = with_document(100, 100);
    h.key_press(Key::N);
    settle(&mut h);
    assert_eq!(h.state().tools.current, Tool::Blur);
}
