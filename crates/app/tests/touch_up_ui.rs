//! Blur, Sharpen, Smudge, Dodge, Burn, Sponge and the Mixer Brush in the app.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;

/// Red on the left half, blue on the right.
fn halves() -> App {
    let mut h = with_document(120, 60);
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    let layer = tab.doc.layer_mut(id).unwrap();
    for y in 0..60 {
        for x in 0..120 {
            let c = if x < 60 {
                [200, 40, 40, 255]
            } else {
                [40, 40, 200, 255]
            };
            layer.pixels.set8(x, y, c);
        }
    }
    settle(&mut h);
    h
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

#[test]
fn every_touch_up_tool_is_built() {
    for tool in [
        Tool::Blur,
        Tool::Sharpen,
        Tool::Smudge,
        Tool::Dodge,
        Tool::Burn,
        Tool::Sponge,
        Tool::MixerBrush,
    ] {
        assert!(tool.available(), "{} is built", tool.label());
    }
    assert_eq!(Tool::MixerBrush.label(), "Mixer Brush");
}

#[test]
fn blur_softens_the_seam_in_one_undo_step() {
    let mut h = halves();
    h.state_mut().tools.options.touch.blur.size = 20.0;
    h.state_mut().tools.options.touch.blur.opacity = 1.0;
    choose(&mut h, Tool::Blur);
    drag(&mut h, (40.0, 30.0), (80.0, 30.0));
    let seam = pixel(&h, 59, 30);
    assert!(seam[2] > 40, "blue leaked into the red edge: {seam:?}");
    assert_eq!(pixel(&h, 5, 30), [200, 40, 40, 255]);
    assert_eq!(steps(&h), 1);
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 59, 30), [200, 40, 40, 255]);
}

#[test]
fn dodge_lightens_and_burn_darkens_and_the_range_is_offered() {
    let mut h = halves();
    h.state_mut().tools.options.touch.dodge.size = 30.0;
    h.state_mut().tools.options.touch.dodge.opacity = 1.0;
    choose(&mut h, Tool::Dodge);
    h.step();
    assert!(h.query_by_label("Range").is_some());
    let before = pixel(&h, 30, 30);
    drag(&mut h, (20.0, 30.0), (40.0, 30.0));
    assert!(pixel(&h, 30, 30)[0] > before[0], "dodge lightened the red");
    let mut h = halves();
    h.state_mut().tools.options.touch.burn.size = 30.0;
    h.state_mut().tools.options.touch.burn.opacity = 1.0;
    choose(&mut h, Tool::Burn);
    drag(&mut h, (20.0, 30.0), (40.0, 30.0));
    assert!(pixel(&h, 30, 30)[0] < 200, "burn darkened the red");
}

#[test]
fn sponge_desaturates_and_offers_its_mode() {
    let mut h = halves();
    h.state_mut().tools.options.touch.sponge.size = 30.0;
    h.state_mut().tools.options.touch.sponge.opacity = 1.0;
    // Vibrance, on to begin with, would spare a color this strong.
    assert!(h.state().tools.options.touch.vibrance);
    h.state_mut().tools.options.touch.vibrance = false;
    choose(&mut h, Tool::Sponge);
    h.step();
    assert!(h.query_by_label("Mode").is_some());
    drag(&mut h, (20.0, 30.0), (40.0, 30.0));
    let p = pixel(&h, 30, 30);
    assert!(p[0].abs_diff(p[2]) < 20, "close to gray: {p:?}");
}

#[test]
fn smudge_drags_red_into_blue_in_one_undo_step() {
    let mut h = halves();
    h.state_mut().tools.options.touch.smudge.size = 20.0;
    h.state_mut().tools.options.touch.smudge_strength = 0.9;
    choose(&mut h, Tool::Smudge);
    h.step();
    assert!(h.query_all_by_label("Strength").count() > 0);
    drag(&mut h, (40.0, 30.0), (100.0, 30.0));
    let dragged = pixel(&h, 70, 30);
    assert!(dragged[0] > 100, "red was carried over: {dragged:?}");
    assert_eq!(pixel(&h, 110, 5), [40, 40, 200, 255]);
    assert_eq!(steps(&h), 1);
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 70, 30), [40, 40, 200, 255]);
}

#[test]
fn the_mixer_brush_lays_down_the_foreground_and_shows_its_controls() {
    let mut h = halves();
    h.state_mut().foreground = [30, 200, 30, 255];
    h.state_mut().tools.options.touch.mixer.size = 20.0;
    h.state_mut().tools.options.touch.mixer_brush.mixing.wet = 0.0;
    choose(&mut h, Tool::MixerBrush);
    h.step();
    for label in ["Wet", "Load", "Flow"] {
        assert!(h.query_all_by_label(label).count() > 0, "{label}");
    }
    drag(&mut h, (20.0, 30.0), (50.0, 30.0));
    let p = pixel(&h, 40, 30);
    assert!(p[1] > p[0] && p[1] > p[2], "green went down: {p:?}");
    assert_eq!(steps(&h), 1);
}

#[test]
fn touch_up_tools_refuse_to_work_on_a_mask() {
    let mut h = halves();
    run_command(&mut h, Command::MaskRevealAll);
    assert!(h.state().tab().unwrap().mask_target().is_some());
    for tool in [Tool::Blur, Tool::Smudge, Tool::Dodge] {
        choose(&mut h, tool);
        h.state_mut().status.clear();
        drag(&mut h, (20.0, 30.0), (50.0, 30.0));
        assert!(
            h.state().status.contains("not on masks"),
            "{}",
            tool.label()
        );
    }
    assert_eq!(steps(&h), 1, "only the mask was added");
}
