//! 0.3 Phase 18.8: the windows of Blur Gallery, Lens Blur and Lighting
//! Effects.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, button, run_command, settle};
use egui::Key;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::stage::{Stage, large};
use photogon_core::doc::SmartWork;
use photogon_core::filter::fx::FxKind;
use photogon_core::filter::window::{Blurs, Large, LightKind, Lights};
use photogon_core::select::{self, SelectOp};
use photogon_core::{Document, IRect, LayerKind, Rgba8};

/// Checks of 4 pixels on 400 × 300.
fn checks() -> App {
    let mut doc = Document::new(400, 300, Some([255; 4]));
    let px: Vec<Rgba8> = (0..400 * 300)
        .map(|i| {
            let v = if (i % 400 / 4 + i / 400 / 4) % 2 == 0 {
                30
            } else {
                225
            };
            [v, v, v, 255]
        })
        .collect();
    let canvas = doc.canvas();
    doc.active_layer_mut().unwrap().write_canvas8(canvas, &px);
    let mut h = common::harness();
    h.state_mut().new_untitled(doc);
    h.step();
    h
}

fn open(h: &mut App, kind: FxKind) {
    let ctx = h.ctx.clone();
    h.state_mut().run_fx(&ctx, kind);
    settle(h);
}

fn work(h: &App) -> &large::Work {
    match &h.state().stage {
        Some(Stage::Large(w)) => w,
        _ => panic!("no window"),
    }
}

fn blurs(h: &App) -> &Blurs {
    match &work(h).large {
        Large::BlurGallery(b) => b,
        _ => panic!("not Blur Gallery"),
    }
}

fn lights(h: &App) -> &Lights {
    match &work(h).large {
        Large::Lighting(l) => l,
        _ => panic!("not Lighting Effects"),
    }
}

/// Drags on the window's picture.
fn drag(h: &mut App, from: (f32, f32), to: (f32, f32)) {
    let view = work(h).easel.view;
    let at = |p: (f32, f32)| view.to_screen(egui::pos2(p.0, p.1));
    let (a, b) = (at(from), at(to));
    h.input_mut().events.push(egui::Event::PointerMoved(a));
    h.step();
    button(h, a, true);
    h.step();
    for t in [0.3, 0.7, 1.0] {
        let p = a + (b - a) * t;
        h.input_mut().events.push(egui::Event::PointerMoved(p));
        h.step();
    }
    button(h, b, false);
    settle(h);
}

fn ok(h: &mut App) {
    h.get_by_label("OK").click();
    settle(h);
    assert!(h.state().stage.is_none());
}

/// How much the checks stand out round a place.
fn contrast(h: &App, x: i32, y: i32) -> u8 {
    let doc = &h.state().tab().unwrap().doc;
    let px = photogon_core::composite::render_display(doc, IRect::new(x - 5, y - 5, 10, 10));
    let all = px.iter().map(|p| p[0]);
    all.clone().max().unwrap() - all.min().unwrap()
}

#[test]
fn iris_pins_are_added_shaped_and_removed_on_the_picture() {
    let mut h = checks();
    open(&mut h, FxKind::IrisBlur);
    let i = blurs(&h).irises[0];
    assert_eq!(i.at, (200.0, 150.0));
    assert!((i.radius.0 - 108.0).abs() < 0.01 && (i.radius.1 - 108.0).abs() < 0.01);
    // Its middle, then the end of its first axis.
    drag(&mut h, (200.0, 150.0), (100.0, 150.0));
    assert!((blurs(&h).irises[0].at.0 - 100.0).abs() < 1.0);
    drag(&mut h, (208.0, 150.0), (160.0, 150.0));
    let i = blurs(&h).irises[0];
    assert!((i.radius.0 - 60.0).abs() < 1.5 && (i.radius.1 - 108.0).abs() < 0.1);
    // A click beside it adds another one.
    drag(&mut h, (330.0, 150.0), (331.0, 150.0));
    assert_eq!(blurs(&h).irises.len(), 2);
    ok(&mut h);
    assert!(contrast(&h, 100, 150) > 170 && contrast(&h, 330, 150) > 170);
    assert!(contrast(&h, 200, 20) < 40, "{}", contrast(&h, 200, 20));
    let tab = h.state().tab().unwrap();
    assert_eq!(tab.history.last_label(), Some("Blur Gallery"));
    // Once more with the last settings.
    assert!(Command::LastFilter.enabled(h.state()));
}

#[test]
fn delete_undo_and_paths() {
    let mut h = checks();
    open(&mut h, FxKind::PathBlur);
    assert_eq!(blurs(&h).paths[0].points.len(), 2);
    // A drag on a free place draws another path; a click on it bends it.
    drag(&mut h, (60.0, 60.0), (160.0, 60.0));
    assert_eq!(blurs(&h).paths.len(), 2);
    drag(&mut h, (110.0, 60.0), (110.0, 90.0));
    let points = &blurs(&h).paths[1].points;
    assert_eq!(points.len(), 3);
    assert!((points[1].1 - 90.0).abs() < 1.0, "{points:?}");
    h.key_press(Key::Delete);
    settle(&mut h);
    assert_eq!(blurs(&h).paths.len(), 1);
    h.get_by_label("Undo").click();
    settle(&mut h);
    assert_eq!(blurs(&h).paths.len(), 2);
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert!(contrast(&h, 200, 150) > 170, "nothing was changed");
}

#[test]
fn on_a_smart_object_the_settings_come_back() {
    let mut h = checks();
    run_command(&mut h, Command::ConvertToSmart);
    open(&mut h, FxKind::TiltShiftBlur);
    ok(&mut h);
    assert!(contrast(&h, 200, 150) > 170 && contrast(&h, 200, 20) < 60);
    let filters = |h: &App| {
        let doc = &h.state().tab().unwrap().doc;
        match &doc.active_layer().unwrap().props.kind {
            LayerKind::Smart(s) => s.filters.clone(),
            _ => panic!("not smart"),
        }
    };
    assert_eq!(filters(&h).len(), 1);
    let id = h.state().tab().unwrap().doc.active.unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().edit_smart_filter(&ctx, id, 0);
    settle(&mut h);
    assert_eq!(blurs(&h).tilts.len(), 1);
    drag(&mut h, (200.0, 150.0), (200.0, 40.0));
    ok(&mut h);
    let all = filters(&h);
    assert_eq!(all.len(), 1);
    let SmartWork::Large(work) = &all[0].work else {
        panic!("another filter");
    };
    let Large::BlurGallery(b) = &**work else {
        panic!("another window");
    };
    assert!((b.tilts[0].at.1 - 40.0).abs() < 1.0);
    assert!(contrast(&h, 200, 40) > 170 && contrast(&h, 200, 280) < 60);
}

#[test]
fn a_channel_is_the_depth_and_a_click_chooses_what_is_sharp() {
    let mut h = checks();
    let tab = h.state_mut().tab_mut().unwrap();
    let mark = select::rectangle(IRect::new(200, 0, 200, 300), tab.doc.canvas());
    select::apply(&mut tab.doc, mark, SelectOp::Replace, 0.0);
    let id = tab.doc.save_selection(None, SelectOp::Replace).unwrap();
    tab.doc.selection = None;
    let name = tab.doc.channel(id).unwrap().name.clone();
    h.step();
    open(&mut h, FxKind::LensBlur);
    h.get_by_role_and_label(egui::Role::ComboBox, "Source")
        .click();
    settle(&mut h);
    h.get_by_label(&name).click();
    settle(&mut h);
    // The right half is white; clicking there makes it sharp.
    drag(&mut h, (300.0, 150.0), (300.0, 150.0));
    let Large::LensBlur(l) = &work(&h).large else {
        panic!("not Lens Blur");
    };
    assert_eq!(l.focus, 255.0);
    ok(&mut h);
    assert!(contrast(&h, 300, 150) > 170 && contrast(&h, 80, 150) < 40);
}

#[test]
fn lights_are_added_moved_and_colored() {
    let mut h = checks();
    open(&mut h, FxKind::LightingEffects);
    assert_eq!(lights(&h).lights.len(), 1);
    h.get_by_label("+ Point").click();
    settle(&mut h);
    assert_eq!(lights(&h).lights.len(), 2);
    assert_eq!(lights(&h).lights[1].kind, LightKind::Point);
    let at = lights(&h).lights[1].at;
    drag(&mut h, at, (300.0, 220.0));
    let l = lights(&h).lights[1];
    assert!((l.at.0 - 300.0).abs() < 1.0 && (l.at.1 - 220.0).abs() < 1.0);
    h.key_press(Key::Delete);
    settle(&mut h);
    assert_eq!(lights(&h).lights.len(), 1);
    ok(&mut h);
    let label = h.state().tab().unwrap().history.last_label();
    assert_eq!(label, Some("Lighting Effects"));
}
