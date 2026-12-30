//! Adjustment layers in Properties: tabs, the curve graph and its keys, the
//! tools used on the picture, and the row of buttons below.

#![allow(clippy::unwrap_used)]

mod common;

use common::mouse::drag_with;
use common::panels::{click, only_panel};
use common::{App, button, frames, pixel, run_command, screen, settle, with_document};
use egui::{Key, Modifiers, Pos2, vec2};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::workspace::layout::PanelId;
use photogon_core::adjust::Adjustment;
use photogon_core::{IRect, LayerKind, Px};

/// Left half dark gray, right half blue.
fn picture() -> App {
    let mut h = with_document(600, 400);
    let tab = h.state_mut().tab_mut().unwrap();
    tab.edit("Picture", |doc| {
        let px: Vec<Px> = (0..600 * 400)
            .map(|i| {
                if i % 600 < 300 {
                    [0.4, 0.4, 0.4, 1.0]
                } else {
                    [0.1, 0.2, 0.8, 1.0]
                }
            })
            .collect();
        let layer = doc.active_layer_mut().unwrap();
        layer.write_canvas(IRect::new(0, 0, 600, 400), &px);
    });
    settle(&mut h);
    h
}

fn with_layer(command: C) -> App {
    let mut h = picture();
    h.state_mut().new_adjustment_layer(command);
    only_panel(&mut h, PanelId::Properties);
    settle(&mut h);
    h
}

fn settings(h: &App) -> Adjustment {
    let doc = &h.state().tab().unwrap().doc;
    match &doc.active_layer().unwrap().props.kind {
        LayerKind::Adjustment(a) => (**a).clone(),
        _ => panic!("not an adjustment layer"),
    }
}

fn curve(h: &App) -> Vec<(u8, u8)> {
    match settings(h) {
        Adjustment::Curves(all) => all[0].clone(),
        _ => panic!("not curves"),
    }
}

fn press(h: &mut App, at: Pos2) {
    h.hover_at(at);
    h.step();
    button(h, at, true);
    h.step();
    button(h, at, false);
    frames(h);
}

fn graph_at(h: &App, x: f32, y: f32) -> Pos2 {
    let r = h.get_by_label("Curve").rect();
    r.min + vec2(x / 255.0, 1.0 - y / 255.0) * r.size()
}

#[test]
fn points_are_chosen_nudged_and_deleted_from_the_keyboard() {
    let mut h = with_layer(C::Curves);
    let at = graph_at(&h, 128.0, 160.0);
    press(&mut h, at);
    let p = curve(&h);
    assert_eq!(p.len(), 3);
    assert!(
        p[1].0.abs_diff(128) < 3 && p[1].1.abs_diff(160) < 3,
        "{p:?}"
    );
    h.key_press(Key::ArrowUp);
    h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
    frames(&mut h);
    assert_eq!(curve(&h)[1], (p[1].0 + 10, p[1].1 + 1));
    // A right-click leaves the point alone.
    let at = graph_at(&h, f32::from(p[1].0 + 10), f32::from(p[1].1 + 1));
    common::mouse::click_at(&mut h, at, egui::PointerButton::Secondary);
    frames(&mut h);
    assert_eq!(curve(&h).len(), 3);
    press(&mut h, at);
    h.key_press(Key::Delete);
    frames(&mut h);
    assert_eq!(curve(&h), vec![(0, 0), (255, 255)]);
    // Delete went to the graph, not to the layer.
    assert!(matches!(settings(&h), Adjustment::Curves(_)));
}

#[test]
fn dragging_a_point_off_the_graph_removes_it() {
    let mut h = with_layer(C::Curves);
    let at = graph_at(&h, 100.0, 60.0);
    press(&mut h, at);
    assert_eq!(curve(&h).len(), 3);
    h.hover_at(at);
    h.step();
    button(&mut h, at, true);
    h.step();
    h.hover_at(at - vec2(0.0, 400.0));
    h.step();
    assert_eq!(curve(&h).len(), 2);
    // Coming back with the button still down brings it back.
    h.hover_at(at + vec2(4.0, -4.0));
    h.step();
    assert_eq!(curve(&h).len(), 3);
    h.hover_at(at - vec2(0.0, 400.0));
    h.step();
    button(&mut h, at - vec2(0.0, 400.0), false);
    frames(&mut h);
    assert_eq!(curve(&h).len(), 2);
}

#[test]
fn the_on_image_tool_bends_the_curve_where_the_picture_is_dragged() {
    let mut h = with_layer(C::Curves);
    let steps = h.state().tab().unwrap().history.applied();
    let hand = "On-image adjustment tool: drag up or down on the picture to change its tone";
    click(&mut h, hand);
    let from = screen(&h, 100.0, 200.0);
    drag_with(&mut h, from, from - vec2(0.0, 40.0), Modifiers::NONE);
    settle(&mut h);
    let p = curve(&h);
    assert_eq!(p, vec![(0, 0), (102, 142), (255, 255)]);
    assert!(pixel(&h, 100, 200)[0].abs_diff(142) < 3);
    let tab = h.state().tab().unwrap();
    assert_eq!(tab.history.applied(), steps + 1);
    assert_eq!(tab.history.last_label(), Some("Modify Curves Layer"));
}

#[test]
fn eyedroppers_and_the_channel_menu_work_on_a_layer() {
    let mut h = with_layer(C::Levels);
    click(
        &mut h,
        "Set white point: click a pixel that should become white",
    );
    let at = screen(&h, 100.0, 200.0);
    press(&mut h, at);
    settle(&mut h);
    let Adjustment::Levels(all) = settings(&h) else {
        panic!("levels");
    };
    assert_eq!((all[1].white, all[2].white, all[3].white), (102, 102, 102));
    assert_eq!(pixel(&h, 100, 200), [255; 4]);
    h.get_by_label("Input black");
    h.get_by_label("Output white");
}

#[test]
fn hue_saturation_and_black_white_pick_the_color_that_was_dragged() {
    let mut h = with_layer(C::HueSaturation);
    let hand = "On-image adjustment tool: drag sideways on a color to change its saturation, \
                with Ctrl its hue";
    click(&mut h, hand);
    let from = screen(&h, 450.0, 200.0);
    drag_with(&mut h, from, from - vec2(50.0, 0.0), Modifiers::NONE);
    let Adjustment::HueSaturation { ranges, .. } = settings(&h) else {
        panic!("hue and saturation");
    };
    assert_eq!(ranges.unwrap()[4], [0, -50, 0]);

    let mut h = with_layer(C::BlackWhite);
    let hand = "On-image adjustment tool: drag sideways on a color to change its slider";
    click(&mut h, hand);
    let from = screen(&h, 450.0, 200.0);
    drag_with(&mut h, from, from + vec2(30.0, 0.0), Modifiers::NONE);
    let Adjustment::BlackWhite { weights, .. } = settings(&h) else {
        panic!("black and white");
    };
    assert_eq!(weights, [40, 40, 50]);
}

#[test]
fn the_tabs_and_the_buttons_below_do_what_they_say() {
    let mut h = with_layer(C::Threshold);
    let plain = [102, 102, 102, 255];
    let before = pixel(&h, 100, 200);
    let id = h.state().tab().unwrap().doc.active.unwrap();
    photogon::panels::adjusting::change(h.state_mut(), id, Adjustment::Threshold { level: 60 });
    settle(&mut h);
    let after = pixel(&h, 100, 200);
    assert_ne!(before, after);
    // The \ key shows it as it was, and the mask overlay stays off.
    h.key_down(Key::Backslash);
    settle(&mut h);
    let state = h.state();
    let tab = state.tab().unwrap();
    assert!(state.layer_panel.adjusting.view_previous(tab).is_some());
    assert!(tab.proof.aids.mask_overlay.is_none());
    h.key_up(Key::Backslash);
    settle(&mut h);
    let state = h.state();
    let adjusting = &state.layer_panel.adjusting;
    assert!(adjusting.view_previous(state.tab().unwrap()).is_none());

    click(&mut h, "Reset to adjustment defaults");
    assert_eq!(settings(&h), Adjustment::Threshold { level: 128 });
    click(&mut h, "Toggle layer visibility");
    settle(&mut h);
    assert_eq!(pixel(&h, 100, 200), plain);
    click(&mut h, "Toggle layer visibility");
    let clip = "This adjustment affects all layers below. Click to clip to the layer below";
    click(&mut h, clip);
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.active_layer().unwrap().props.clipped);

    click(&mut h, "Masks");
    assert!(h.query_all_by_label("Density").next().is_some());
    assert!(h.query_by_label("Reset to adjustment defaults").is_none());
    click(&mut h, "Threshold");
    h.get_by_label("Reset to adjustment defaults");
}

#[test]
fn the_curves_dialog_samples_the_picture_itself() {
    let mut h = picture();
    run_command(&mut h, C::Curves);
    settle(&mut h);
    click(
        &mut h,
        "Set black point: click a pixel that should become black",
    );
    let at = screen(&h, 100.0, 300.0);
    press(&mut h, at);
    settle(&mut h);
    assert_eq!(pixel(&h, 100, 200)[..3], [0, 0, 0]);
    let at = graph_at(&h, 180.0, 90.0);
    press(&mut h, at);
    h.get_by_label("Input");
    h.get_by_label("Output");
    click(&mut h, "OK");
    settle(&mut h);
    assert_eq!(pixel(&h, 100, 200)[..3], [0, 0, 0]);
}
