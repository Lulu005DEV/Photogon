//! The Pencil, the brush options bar and the Brush Settings panel.

#![allow(clippy::unwrap_used)]

mod common;

use common::{choose, drag, pixel, screen, settle, with_document};
use egui::{Event, TouchDeviceId, TouchId, TouchPhase};
use egui_kittest::kittest::Queryable;
use photogon::tools::{Tool, input::pen_pressure};
use photogon_core::paint::{BrushSettings, Control, Symmetry};

#[test]
fn the_pencil_draws_hard_edges_in_one_undo_step() {
    let mut h = with_document(200, 120);
    choose(&mut h, Tool::Pencil);
    h.state_mut().tools.options.pencil.size = 6.0;
    drag(&mut h, (30.0, 40.3), (170.0, 70.7));
    let mut mixed = 0;
    for y in 30..90 {
        for x in 20..180 {
            let p = pixel(&h, x, y);
            if p[0] != 0 && p[0] != 255 {
                mixed += 1;
            }
        }
    }
    assert_eq!(mixed, 0, "no anti-aliased pixels");
    assert_eq!(pixel(&h, 100, 55)[0], 0);
    assert_eq!(h.state().tab().unwrap().history.applied(), 1);
}

#[test]
fn the_brush_bar_offers_mode_smoothing_and_airbrush_and_the_pencil_does_not_offer_hardness() {
    let mut h = with_document(100, 100);
    choose(&mut h, Tool::Brush);
    h.get_by_label("Mode");
    assert!(h.query_all_by_label("Smoothing").count() > 0);
    assert!(h.query_all_by_label("Hardness").count() > 0);
    h.get_by_label("Airbrush");
    choose(&mut h, Tool::Pencil);
    h.get_by_label("Mode");
    assert!(h.query_by_label("Hardness").is_none());
    assert!(h.query_by_label("Airbrush").is_none());
}

/// A window tall enough that every Brush Settings heading is on screen.
fn tall_document(width: u32, height: u32) -> common::App {
    let mut h: common::App = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1360.0, 2200.0))
        .with_step_dt(1.0 / 60.0)
        .build_eframe(|cc| photogon::PhotogonApp::with_config(&cc.egui_ctx, None));
    let doc = photogon_core::Document::new(width, height, Some([255; 4]));
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    h
}

fn open_settings(h: &mut common::App) {
    common::only_panel(h, photogon::workspace::layout::PanelId::BrushSettings);
}

#[test]
fn the_settings_panel_edits_the_brush_of_the_current_tool() {
    let mut h = tall_document(100, 100);
    choose(&mut h, Tool::Brush);
    open_settings(&mut h);
    common::click(&mut h, "Shape Dynamics");
    h.get_by_label("Flip X jitter").click();
    h.step();
    assert!(h.state().tools.options.brush.dynamics.flip_x);
    assert!(!h.state().tools.options.eraser.dynamics.flip_x);
    choose(&mut h, Tool::Eraser);
    h.step();
    h.get_by_label("Angle control");
    assert!(!h.state().tools.options.eraser.dynamics.flip_x);
}

#[test]
fn symmetry_chosen_in_the_panel_mirrors_the_stroke() {
    let mut h = tall_document(200, 120);
    choose(&mut h, Tool::Brush);
    h.state_mut().tools.options.brush.size = 8.0;
    h.state_mut().tools.options.brush.hardness = 1.0;
    open_settings(&mut h);
    common::click(&mut h, "Symmetry");
    h.get_by_label("Symmetry lines").click();
    for _ in 0..4 {
        h.step();
    }
    h.get_by_label("Vertical mirror").click();
    h.step();
    assert_eq!(h.state().tools.options.brush.symmetry, Symmetry::Vertical);
    drag(&mut h, (40.0, 60.0), (60.0, 60.0));
    assert_eq!(pixel(&h, 50, 60)[0], 0);
    assert_eq!(pixel(&h, 150, 60)[0], 0, "the mirror image");
    assert_eq!(pixel(&h, 100, 60)[0], 255);
}

#[test]
fn pen_pressure_follows_touch_events() {
    let touch = |phase, force| Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(0),
        phase,
        pos: egui::pos2(0.0, 0.0),
        force,
    };
    assert_eq!(pen_pressure(&[], None), None);
    assert_eq!(
        pen_pressure(&[touch(TouchPhase::Start, Some(0.4))], None),
        Some(0.4)
    );
    assert_eq!(
        pen_pressure(&[touch(TouchPhase::Move, Some(2.0))], Some(0.4)),
        Some(1.0)
    );
    assert_eq!(
        pen_pressure(&[touch(TouchPhase::End, None)], Some(0.4)),
        None
    );
    assert_eq!(
        pen_pressure(&[touch(TouchPhase::Start, None)], None),
        None,
        "no force reported"
    );
}

#[test]
fn a_light_pen_stroke_is_thinner_than_a_hard_one() {
    let width_after = |force: f32| {
        let mut h = with_document(200, 120);
        choose(&mut h, Tool::Brush);
        let b = &mut h.state_mut().tools.options.brush;
        b.size = 30.0;
        b.hardness = 1.0;
        b.dynamics.size = Control::Pressure;
        let at = screen(&h, 40.0, 60.0);
        h.input_mut().events.push(Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(0),
            phase: TouchPhase::Start,
            pos: at,
            force: Some(force),
        });
        h.step();
        drag(&mut h, (40.0, 60.0), (160.0, 60.0));
        (0..120).filter(|&y| pixel(&h, 100, y)[0] < 128).count()
    };
    let (light, firm) = (width_after(0.2), width_after(1.0));
    assert!(firm > light + 10, "{light} against {firm}");
}

#[test]
fn ticking_a_part_switches_it_on_and_unticking_brings_it_back_later() {
    let mut h = tall_document(100, 100);
    choose(&mut h, Tool::Brush);
    open_settings(&mut h);
    let brush = |h: &common::App| h.state().tools.options.brush;
    for (tick, on) in [
        (
            "Use Noise",
            (|b: &BrushSettings| b.noise) as fn(&BrushSettings) -> bool,
        ),
        ("Use Wet Edges", |b| b.wet_edges),
        ("Use Build-up", |b| b.build_up),
        ("Use Protect Texture", |b| b.protect_texture),
        ("Use Texture", |b| b.texture.enabled),
        ("Use Dual Brush", |b| b.dual.enabled),
        ("Use Brush Pose", |b| b.pose.enabled),
        ("Use Transfer", |b| b.dynamics.transfer_active()),
        ("Use Scattering", |b| b.scatter.amount > 0.0),
        ("Use Color Dynamics", |b| b.colour.is_active()),
        ("Use Smoothing", |b| b.smoothing > 0.0),
    ] {
        assert!(!on(&brush(&h)), "{tick}");
        common::click(&mut h, tick);
        assert!(on(&brush(&h)), "{tick}");
        common::click(&mut h, tick);
        assert!(!on(&brush(&h)), "{tick} off");
    }
    common::click(&mut h, "Use Scattering");
    h.state_mut().tools.options.brush.scatter.amount = 3.5;
    common::click(&mut h, "Use Scattering");
    common::click(&mut h, "Use Scattering");
    assert_eq!(brush(&h).scatter.amount, 3.5, "as it was before");
    h.get_by_label("Both axes");
}

fn take(h: &mut common::App, name: &str) {
    let brush = h.state().brushes.find(name).cloned().unwrap();
    h.state_mut().use_preset(&brush);
    h.step();
}

#[test]
fn a_tip_is_picked_by_its_picture_in_brush_settings() {
    let mut h = tall_document(640, 420);
    choose(&mut h, Tool::Brush);
    open_settings(&mut h);
    common::frames(&mut h);
    common::click(&mut h, "Tip Flat marker");
    let b = h.state().tools.options.brush;
    assert_eq!((b.size, b.roundness), (30.0, 0.2));
    assert_eq!(h.state().brushes.chosen.as_deref(), Some("Flat marker"));
}

#[test]
fn a_brush_belongs_to_the_tool_it_was_chosen_for() {
    let mut h = with_document(640, 420);
    let tip = |h: &common::App| h.state().tools.images.tip.clone();
    choose(&mut h, Tool::Brush);
    take(&mut h, "Dry brush");
    let dry = tip(&h).unwrap();
    choose(&mut h, Tool::Eraser);
    h.step();
    assert!(tip(&h).is_none(), "the Eraser still has its round tip");
    take(&mut h, "Chalk stick");
    assert!(!std::sync::Arc::ptr_eq(&tip(&h).unwrap(), &dry));
    choose(&mut h, Tool::Brush);
    h.step();
    assert!(std::sync::Arc::ptr_eq(&tip(&h).unwrap(), &dry));
}

#[test]
fn protect_texture_keeps_the_texture_when_another_brush_is_chosen() {
    let mut h = tall_document(640, 420);
    choose(&mut h, Tool::Brush);
    open_settings(&mut h);
    take(&mut h, "Chalk stick");
    common::click(&mut h, "Use Protect Texture");
    h.state_mut().tools.options.brush.texture.scale = 222.0;
    let grain = h.state().tools.images.texture.clone().unwrap();
    take(&mut h, "Pastel block");
    let s = h.state();
    assert_eq!(s.tools.options.brush.texture.scale, 222.0);
    let now = s.tools.images.texture.as_ref().unwrap();
    assert!(std::sync::Arc::ptr_eq(now, &grain));
    common::click(&mut h, "Use Protect Texture");
    take(&mut h, "Pastel block");
    assert_ne!(h.state().tools.options.brush.texture.scale, 222.0);
}
