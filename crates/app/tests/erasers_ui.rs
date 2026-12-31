//! Background Eraser, Magic Eraser and Colour Replacement in the app.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;

const RED: [u8; 4] = [200, 30, 30, 255];
const BLUE: [u8; 4] = [30, 30, 200, 255];

/// A document whose left half is red and right half blue.
fn two_colours() -> App {
    let mut h = with_document(120, 60);
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    let layer = tab.doc.layer_mut(id).unwrap();
    for y in 0..60 {
        for x in 0..120 {
            layer.pixels.set8(x, y, if x < 60 { RED } else { BLUE });
        }
    }
    common::settle(&mut h);
    h
}

fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

fn alpha(h: &App, x: i32, y: i32) -> u8 {
    let doc = &h.state().tab().unwrap().doc;
    doc.active_layer().unwrap().pixels.get8(x, y)[3]
}

#[test]
fn the_three_tools_are_in_the_strip_and_the_basic_ones_say_so() {
    for tool in [
        Tool::BackgroundEraser,
        Tool::MagicEraser,
        Tool::ColorReplace,
    ] {
        assert!(tool.available(), "{} is built", tool.label());
    }
    // Settings from when they were basic still find them.
    for name in ["Background Eraser (basic)", "Background Eraser"] {
        assert_eq!(Tool::from_label(name), Some(Tool::BackgroundEraser));
    }
}

#[test]
fn the_magic_eraser_clears_the_clicked_colour_in_one_undoable_step() {
    let mut h = two_colours();
    choose(&mut h, Tool::MagicEraser);
    drag(&mut h, (10.0, 10.0), (10.0, 10.0));
    assert_eq!(alpha(&h, 10, 10), 0);
    assert_eq!(alpha(&h, 30, 30), 0);
    assert_eq!(alpha(&h, 90, 30), 255, "the blue half stays");
    assert_eq!(steps(&h), 1);
    run_command(&mut h, Command::Undo);
    assert_eq!(alpha(&h, 10, 10), 255);
}

#[test]
fn the_background_eraser_leaves_the_other_colour_and_undoes_in_one_step() {
    let mut h = two_colours();
    h.state_mut().tools.options.erasers.background.size = 30.0;
    h.state_mut().tools.options.erasers.background.hardness = 1.0;
    h.state_mut().tools.options.erasers.background_sampling = photogon_core::paint::Sampling::Once;
    choose(&mut h, Tool::BackgroundEraser);
    drag(&mut h, (30.0, 30.0), (90.0, 30.0));
    assert_eq!(alpha(&h, 30, 30), 0, "red under the start is gone");
    assert_eq!(alpha(&h, 90, 30), 255, "blue was not the sampled color");
    assert_eq!(steps(&h), 1);
    run_command(&mut h, Command::Undo);
    assert_eq!(alpha(&h, 30, 30), 255);
}

#[test]
fn colour_replacement_recolours_with_the_foreground() {
    let mut h = two_colours();
    h.state_mut().foreground = [40, 200, 40, 255];
    h.state_mut().tools.options.erasers.replace.size = 30.0;
    h.state_mut().tools.options.erasers.replace.hardness = 1.0;
    choose(&mut h, Tool::ColorReplace);
    drag(&mut h, (30.0, 30.0), (50.0, 30.0));
    let now = pixel(&h, 40, 30);
    assert!(now[1] > now[0] && now[1] > now[2], "turned green: {now:?}");
    assert_eq!(pixel(&h, 100, 30), BLUE);
    assert_eq!(steps(&h), 1);
}

#[test]
fn the_eraser_tools_refuse_to_work_on_a_mask() {
    let mut h = two_colours();
    run_command(&mut h, Command::MaskRevealAll);
    assert!(h.state().tab().unwrap().mask_target().is_some());
    choose(&mut h, Tool::BackgroundEraser);
    drag(&mut h, (30.0, 30.0), (50.0, 30.0));
    assert!(h.state().status.contains("not on masks"));
    assert_eq!(steps(&h), 1, "only the mask was added");
    choose(&mut h, Tool::MagicEraser);
    drag(&mut h, (10.0, 10.0), (10.0, 10.0));
    assert!(h.state().status.contains("not on masks"));
}

#[test]
fn the_options_bars_show_their_controls() {
    let mut h = two_colours();
    choose(&mut h, Tool::BackgroundEraser);
    h.step();
    assert!(h.query_all_by_label("Tolerance").count() > 0);
    for label in ["Sampling", "Limits", "Protect Foreground Color"] {
        assert!(h.query_all_by_label(label).count() > 0, "{label}");
    }
    choose(&mut h, Tool::MagicEraser);
    h.step();
    assert!(h.query_by_label("Contiguous").is_some());
    assert!(h.query_by_label("Anti-alias").is_some());
    choose(&mut h, Tool::ColorReplace);
    h.step();
    for label in ["Sampling", "Limits", "Mode", "Anti-alias"] {
        assert!(h.query_all_by_label(label).count() > 0, "{label}");
    }
}

#[test]
fn the_brush_rubs_out_while_the_tilde_key_is_held() {
    let mut h = two_colours();
    h.state_mut().tools.options.brush.size = 12.0;
    choose(&mut h, Tool::Brush);
    h.key_down(egui::Key::Backtick);
    h.step();
    drag(&mut h, (20.0, 30.0), (30.0, 30.0));
    h.key_up(egui::Key::Backtick);
    common::settle(&mut h);
    assert_eq!(alpha(&h, 25, 30), 0, "erased with the brush");
    assert_eq!(h.state().tools.current, Tool::Brush);
    drag(&mut h, (40.0, 30.0), (50.0, 30.0));
    assert_eq!(alpha(&h, 45, 30), 255, "and paints again after it");
}

#[test]
fn the_magic_eraser_leaves_the_picture_alone_in_quick_mask_mode() {
    let mut h = two_colours();
    run_command(&mut h, Command::QuickMask);
    choose(&mut h, Tool::MagicEraser);
    drag(&mut h, (30.0, 30.0), (30.0, 30.0));
    assert_eq!(alpha(&h, 30, 30), 255);
    let said = h.state().status.clone();
    assert!(said.contains("not on masks"), "{said}");
}
