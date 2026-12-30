//! 0.3 Phase 19: the pages of the new brush settings, smoothing on the
//! canvas, the pen's lean and eraser end, and the Mixer Brush.

#![allow(clippy::unwrap_used)]

mod common;

use common::{choose, drag, frames, pixel, screen, settle, steps, with_document};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use photogon::tools::Tool;
use photogon::tools::stylus::{Stylus, hear};
use photogon_core::paint::{Control, Pen, TipKind, Turning};

fn tall() -> common::App {
    let mut h: common::App = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1360.0, 2200.0))
        .with_step_dt(1.0 / 60.0)
        .build_eframe(|cc| photogon::PhotogonApp::with_config(&cc.egui_ctx, None));
    let doc = photogon_core::Document::new(300, 200, Some([255; 4]));
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    choose(&mut h, Tool::Brush);
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::BrushSettings);
    h
}

fn from_list(h: &mut common::App, list: &str, entry: &str) {
    h.get_by_role_and_label(Role::ComboBox, list).click();
    settle(h);
    h.get_all_by_label(entry).last().unwrap().click();
    settle(h);
}

#[test]
fn a_pen_can_be_chosen_to_drive_the_angle_the_roundness_and_the_scatter() {
    let mut h = tall();
    common::click(&mut h, "Shape Dynamics");
    from_list(&mut h, "Angle control", "Rotation");
    from_list(&mut h, "Roundness control", "Pen Tilt");
    common::click(&mut h, "Scattering");
    from_list(&mut h, "Scatter control", "Stylus Wheel");
    let b = h.state().tools.options.brush;
    assert_eq!(b.dynamics.angle, Turning::Rotation);
    assert_eq!(b.dynamics.roundness, Control::Tilt);
    assert_eq!(b.scatter.control, Control::Wheel);
}

#[test]
fn the_tip_can_be_made_of_bristles_or_a_point_that_is_sharpened_again() {
    let mut h = tall();
    from_list(&mut h, "Tip kind", "Bristle");
    assert_eq!(h.state().tools.options.brush.tip, TipKind::Bristle);
    assert!(h.query_all_by_label("Stiffness").count() > 0);
    from_list(&mut h, "Tip kind", "Erodible");
    h.state_mut().tools.options.brush.erodible.softness = 1.0;
    h.state_mut().tools.options.brush.size = 30.0;
    drag(&mut h, (30.0, 50.0), (270.0, 50.0));
    drag(&mut h, (30.0, 80.0), (270.0, 80.0));
    let worn = h.state().tools.wear;
    assert!(worn > 0.1, "{worn}");
    settle(&mut h);
    common::click(&mut h, "Sharpen Tip");
    assert_eq!(h.state().tools.wear, 0.0);
}

/// The last painted pixel of the row at y = 50.
fn end(h: &common::App) -> i32 {
    (0..290).rev().find(|&x| pixel(h, x, 50)[0] < 128).unwrap()
}

#[test]
fn a_smoothed_line_catches_up_while_the_pointer_rests_and_a_string_does_not() {
    let mut h = with_document(300, 100);
    choose(&mut h, Tool::Brush);
    let b = &mut h.state_mut().tools.options.brush;
    (b.size, b.hardness, b.smoothing) = (6.0, 1.0, 0.9);
    b.smooth.zoom = false;
    let line = |h: &mut common::App, wait: usize| {
        let (from, to) = (screen(h, 20.0, 50.0), screen(h, 220.0, 50.0));
        h.hover_at(from);
        h.step();
        common::button(h, from, true);
        h.step();
        for n in 1..=8 {
            h.hover_at(from + (to - from) * (n as f32 / 8.0));
            h.step();
        }
        for _ in 0..wait {
            h.step();
        }
        common::button(h, to, false);
        h.step();
    };
    line(&mut h, 0);
    let short = end(&h);
    assert!(short < 190, "{short}");
    line(&mut h, 120);
    assert!(end(&h) >= 215, "{}", end(&h));

    common::run(&mut h, photogon::commands::Command::Undo);
    common::run(&mut h, photogon::commands::Command::Undo);
    let b = &mut h.state_mut().tools.options.brush;
    (b.smoothing, b.smooth.pulled) = (0.5, true);
    line(&mut h, 120);
    let long = 50.0;
    assert!((end(&h) as f32 - (222.0 - long)).abs() < 4.0, "{}", end(&h));
}

#[test]
fn the_ways_of_smoothing_are_in_a_menu_in_the_options_bar() {
    let mut h = with_document(100, 100);
    choose(&mut h, Tool::Brush);
    settle(&mut h);
    common::click(&mut h, "Smoothing Options");
    settle(&mut h);
    common::click(&mut h, "Pulled String Mode");
    assert!(h.state().tools.options.brush.smooth.pulled);
    common::click(&mut h, "Catch-up on Stroke End");
    assert!(h.state().tools.options.brush.smooth.at_end);
}

#[test]
fn the_lean_of_a_pen_sets_the_size_and_its_other_end_erases() {
    let mut h = with_document(300, 200);
    choose(&mut h, Tool::Brush);
    let b = &mut h.state_mut().tools.options.brush;
    (b.size, b.hardness) = (40.0, 1.0);
    b.dynamics.size = Control::Tilt;
    let leaning = |lean: f32, eraser: bool| Stylus {
        pen: Pen {
            tilt: Some((lean, 0.0)),
            ..Pen::pressed(1.0)
        },
        eraser,
    };
    let tall = |h: &common::App, y: i32| {
        (y - 25..y + 25)
            .map(|y| pixel(h, 150, y))
            .filter(|p| p[0] < 128 && p[3] > 128)
            .count()
    };
    hear(&h.ctx, Some(leaning(0.2, false)));
    drag(&mut h, (30.0, 40.0), (270.0, 40.0));
    hear(&h.ctx, Some(leaning(1.0, false)));
    drag(&mut h, (30.0, 120.0), (270.0, 120.0));
    assert!(tall(&h, 40) < 12 && tall(&h, 120) > 36);

    hear(&h.ctx, Some(leaning(1.0, true)));
    frames(&mut h);
    assert_eq!(h.state().tools.current, Tool::Eraser);
    h.state_mut().tools.options.eraser.size = 60.0;
    drag(&mut h, (30.0, 120.0), (270.0, 120.0));
    assert_eq!(tall(&h, 120), 0);
    hear(&h.ctx, None);
    frames(&mut h);
    assert_eq!(h.state().tools.current, Tool::Brush);
}

#[test]
fn the_mixer_brush_is_loaded_from_the_picture_with_alt() {
    let mut h = with_document(300, 100);
    choose(&mut h, Tool::MixerBrush);
    settle(&mut h);
    let o = &mut h.state_mut().tools.options.touch;
    (o.mixer.size, o.mixer.hardness) = (20.0, 1.0);
    o.mixer_brush.mixing.wet = 0.0;
    h.state_mut().foreground = [220, 20, 20, 255];
    drag(&mut h, (20.0, 30.0), (100.0, 30.0));
    assert_eq!(pixel(&h, 60, 30), [220, 20, 20, 255]);
    assert_eq!(steps(&h), 1);
    // A piece of the red line, then of the white beside it.
    h.state_mut().foreground = [20, 20, 220, 255];
    let at = screen(&h, 60.0, 70.0);
    h.hover_at(at);
    h.step();
    for pressed in [true, false] {
        h.event_modifiers(
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::ALT,
            },
            egui::Modifiers::ALT,
        );
        h.step();
    }
    settle(&mut h);
    assert_eq!(steps(&h), 1, "loading changes nothing");
    drag(&mut h, (30.0, 30.0), (60.0, 30.0));
    assert_eq!(pixel(&h, 40, 30), [255; 4], "white from the picture");
    assert_eq!(pixel(&h, 90, 30), [220, 20, 20, 255]);
}

#[test]
fn a_ready_mixture_sets_wet_load_and_mix_and_the_load_menu_cleans() {
    let mut h = with_document(300, 100);
    choose(&mut h, Tool::MixerBrush);
    settle(&mut h);
    from_list(&mut h, "Mixture", "Moist, Heavy Mix");
    let m = h.state().tools.options.touch.mixer_brush.mixing;
    assert_eq!((m.wet, m.load, m.mix), (0.1, 0.5, 1.0));
    common::click(&mut h, "Current brush load");
    settle(&mut h);
    common::click(&mut h, "Clean Brush");
    settle(&mut h);
    let o = &mut h.state_mut().tools.options.touch;
    o.mixer.size = 20.0;
    o.mixer_brush.mixing.wet = 0.0;
    drag(&mut h, (20.0, 30.0), (100.0, 30.0));
    assert_eq!(pixel(&h, 60, 30), [255; 4], "there is no paint on it");
}
