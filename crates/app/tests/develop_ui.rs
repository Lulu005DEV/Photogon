//! 0.3 Phase 17: the Camera Raw window.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, frames, harness, run, settle};
use egui::{Key, Modifiers, Pos2, pos2};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::develop::{Compare, Kit, MaskKind, Pick, Session};
use photogon_core::develop::knobs::{EXPOSURE, SATURATION};
use photogon_core::develop::{Develop, Shape};
use photogon_core::doc::SmartWork;
use photogon_core::{Document, IRect, LayerKind};

const GRAY: [u8; 4] = [110, 110, 110, 255];

/// A gray picture with a red half at the right.
fn picture() -> App {
    let mut h = harness();
    let mut doc = Document::new(600, 400, Some(GRAY));
    let layer = doc.active_layer_mut().unwrap();
    let red = vec![[190, 50, 40, 255]; 300 * 400];
    layer.write_canvas8(IRect::new(300, 0, 300, 400), &red);
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    h
}

fn enter(h: &mut App) {
    run(h, Command::CameraRawFilter);
    settle(h);
    assert!(h.state().develop.is_some());
}

fn window(h: &mut App) -> &mut Session {
    h.state_mut().develop.as_mut().unwrap()
}

fn set(h: &mut App, change: impl FnOnce(&mut Develop)) {
    change(window(h).now());
    settle(h);
}

fn ok(h: &mut App) {
    h.get_by_label("OK").click();
    settle(h);
    assert!(h.state().develop.is_none());
}

fn at(h: &App, x: i32, y: i32) -> [u8; 4] {
    let doc = &h.state().tab().unwrap().doc;
    let layer = doc.active_layer().unwrap();
    let (ox, oy) = layer.props.offset;
    layer.pixels.get8(x - ox, y - oy)
}

/// A place of the picture on the screen.
fn on(h: &mut App, x: f32, y: f32) -> Pos2 {
    window(h).view.to_screen(pos2(x, y))
}

fn press(h: &mut App, key: Key, modifiers: Modifiers) {
    h.key_press_modifiers(modifiers, key);
    settle(h);
}

fn drag(h: &mut App, from: (f32, f32), to: (f32, f32)) {
    let (a, b) = (on(h, from.0, from.1), on(h, to.0, to.1));
    common::drag_screen(h, a, b);
}

#[test]
fn the_filter_changes_the_layer_and_can_be_undone() {
    let mut h = picture();
    enter(&mut h);
    set(&mut h, |d| d.knobs.0[EXPOSURE] = 1.0);
    let shown = window(&mut h).shots[0].near.as_ref().unwrap();
    assert!(
        shown.block.px[0][0] > 0.55,
        "the picture in the window is brighter"
    );
    ok(&mut h);
    let p = at(&h, 100, 100);
    assert!(
        (145..=162).contains(&p[0]) && p[0] == p[1],
        "one stop: {p:?}"
    );
    run(&mut h, Command::Undo);
    assert_eq!(at(&h, 100, 100), GRAY);
    run(&mut h, Command::LastFilter);
    settle(&mut h);
    assert_eq!(at(&h, 100, 100), p, "Last Filter does it again");
}

#[test]
fn on_a_smart_object_every_setting_stays_changeable() {
    let mut h = picture();
    run(&mut h, Command::ConvertToSmart);
    settle(&mut h);
    enter(&mut h);
    set(&mut h, |d| d.knobs.0[SATURATION] = -100.0);
    ok(&mut h);
    let id = h.state().tab().unwrap().doc.active.unwrap();
    let work = |h: &App| {
        let doc = &h.state().tab().unwrap().doc;
        let LayerKind::Smart(spec) = &doc.layer(id).unwrap().props.kind else {
            panic!("not a smart object");
        };
        match &spec.filters[0].work {
            SmartWork::Develop(d) => d.camera_raw.clone(),
            _ => panic!("not Camera Raw"),
        }
    };
    assert_eq!(work(&h).knobs.0[SATURATION], -100.0);
    let p = at(&h, 450, 100);
    assert!(
        p[0].abs_diff(p[1]) < 3 && p[1].abs_diff(p[2]) < 3,
        "gray: {p:?}"
    );
    // The settings come back as they were left, over the first picture.
    let ctx = h.ctx.clone();
    h.state_mut().edit_smart_filter(&ctx, id, 0);
    settle(&mut h);
    assert_eq!(window(&mut h).photo().now.knobs.0[SATURATION], -100.0);
    set(&mut h, |d| d.knobs.0[SATURATION] = 0.0);
    set(&mut h, |d| d.knobs.0[EXPOSURE] = -1.0);
    ok(&mut h);
    let p = at(&h, 450, 100);
    assert!(p[0] > p[1] + 40, "red again: {p:?}");
    assert_eq!(work(&h).knobs.0[EXPOSURE], -1.0);
}

#[test]
fn undo_steps_and_escape_leave_nothing_behind() {
    let mut h = picture();
    enter(&mut h);
    set(&mut h, |d| d.knobs.0[EXPOSURE] = 1.0);
    set(&mut h, |d| d.vignette[0] = -40.0);
    let ctrl = Modifiers::COMMAND;
    press(&mut h, Key::Z, ctrl);
    let now = window(&mut h).photo().now.clone();
    assert_eq!((now.knobs.0[EXPOSURE], now.vignette[0]), (1.0, 0.0));
    press(&mut h, Key::Z, ctrl | Modifiers::SHIFT);
    assert_eq!(window(&mut h).photo().now.vignette[0], -40.0);
    press(&mut h, Key::R, ctrl);
    assert_eq!(window(&mut h).photo().now, Develop::default());
    press(&mut h, Key::Escape, Modifiers::NONE);
    assert!(h.state().develop.is_none());
    assert_eq!(at(&h, 100, 100), GRAY);
    assert!(!h.state().tab().unwrap().history.can_undo());
}

#[test]
fn the_keys_choose_tools_views_and_warnings() {
    let mut h = picture();
    enter(&mut h);
    for (key, held, kit) in [
        (Key::B, Modifiers::NONE, Kit::Heal),
        (Key::E, Modifiers::SHIFT, Kit::RedEye),
        (Key::M, Modifiers::NONE, Kit::Mask),
        (Key::P, Modifiers::SHIFT, Kit::Presets),
        (Key::E, Modifiers::NONE, Kit::Edit),
    ] {
        press(&mut h, key, held);
        assert_eq!(window(&mut h).kit, kit);
    }
    press(&mut h, Key::C, Modifiers::NONE);
    assert_eq!(window(&mut h).kit, Kit::Edit, "a filter cannot crop");
    press(&mut h, Key::Q, Modifiers::NONE);
    assert_eq!(window(&mut h).compare, Compare::Beside);
    assert!(window(&mut h).shots[1].near.is_some(), "the picture before");
    press(&mut h, Key::Q, Modifiers::SHIFT);
    press(&mut h, Key::O, Modifiers::NONE);
    press(&mut h, Key::U, Modifiers::NONE);
    assert_eq!(window(&mut h).clips, [true; 2]);
    h.get_by_label("Shadow clipping (U)").click();
    settle(&mut h);
    assert_eq!(window(&mut h).clips, [false, true]);
}

#[test]
fn a_gradient_mask_brightens_one_side() {
    let mut h = picture();
    enter(&mut h);
    press(&mut h, Key::L, Modifiers::NONE);
    drag(&mut h, (200.0, 200.0), (400.0, 200.0));
    let s = window(&mut h);
    let d = &s.photo().now;
    assert_eq!(d.masks.len(), 1);
    let Shape::Linear { from, to } = &d.masks[0].parts[0].shape else {
        panic!("not a gradient");
    };
    assert!((from[0] - 1.0 / 3.0).abs() < 0.01 && (to[0] - 2.0 / 3.0).abs() < 0.01);
    set(&mut h, |d| d.masks[0].knobs.0[EXPOSURE] = 1.0);
    ok(&mut h);
    assert!(at(&h, 100, 100)[0] > 140, "{:?}", at(&h, 100, 100));
    let far = at(&h, 550, 100);
    assert!(far[0].abs_diff(190) < 4, "{far:?}");
}

#[test]
fn a_brush_paints_and_erases_and_x_turns_the_mask_round() {
    let mut h = picture();
    enter(&mut h);
    let s = window(&mut h);
    s.take_kit(Kit::Mask);
    s.begin_mask(None, MaskKind::Brush);
    s.mask.size = 80.0;
    s.mask.feather = 0.0;
    settle(&mut h);
    drag(&mut h, (100.0, 100.0), (200.0, 100.0));
    set(&mut h, |d| d.masks[0].knobs.0[EXPOSURE] = 2.0);
    window(&mut h).mask.erase = true;
    drag(&mut h, (100.0, 100.0), (101.0, 100.0));
    ok(&mut h);
    assert!(at(&h, 190, 100)[0] > 170, "{:?}", at(&h, 190, 100));
    assert_eq!(at(&h, 100, 100), GRAY, "erased");
    assert_eq!(at(&h, 100, 300), GRAY, "never painted");
}

#[test]
fn the_dropper_heals_and_presets_work_from_the_window() {
    let mut h = picture();
    enter(&mut h);
    window(&mut h).pick = Some(Pick::White);
    drag(&mut h, (450.0, 200.0), (450.0, 200.0));
    let s = window(&mut h);
    assert_eq!(s.pick, None);
    let k = s.photo().now.knobs.0;
    assert!(k[6] < -30.0, "red light is cooled: {k:?}");
    press(&mut h, Key::B, Modifiers::NONE);
    drag(&mut h, (100.0, 100.0), (130.0, 100.0));
    let r = window(&mut h).photo().now.repairs.clone();
    assert_eq!(r.len(), 1);
    assert!(r[0].points.len() > 2 && r[0].from.is_some());
    press(&mut h, Key::Delete, Modifiers::NONE);
    assert!(window(&mut h).photo().now.repairs.is_empty());
    press(&mut h, Key::P, Modifiers::SHIFT);
    h.get_by_label("Plain gray").click();
    frames(&mut h);
    settle(&mut h);
    ok(&mut h);
    let p = at(&h, 450, 100);
    assert!(p[0].abs_diff(p[1]) < 4, "{p:?}");
}
