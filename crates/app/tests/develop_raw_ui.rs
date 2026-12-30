//! 0.3 Phase 17: raw files in the Camera Raw window. The files are made up;
//! see `dng.rs`.

#![allow(clippy::unwrap_used)]

mod common;
#[allow(dead_code)]
#[path = "../../core/tests/common/dng.rs"]
mod dng;

use std::path::PathBuf;

use common::{App, harness, settle, temp_path};
use dng::{Spec, dng};
use egui::{Key, Modifiers, pos2};
use egui_kittest::kittest::Queryable;
use photogon::develop::{Kit, MaskKind, Session};
use photogon_core::develop::knobs::EXPOSURE;
use photogon_core::develop::settings::Crop;
use photogon_core::develop::{self, Develop};
use photogon_core::doc::ChannelKind;

fn file(name: &str) -> PathBuf {
    let path = temp_path(name);
    let spec = Spec::flat(30000);
    std::fs::write(&path, dng(&spec)).unwrap();
    let _ = std::fs::remove_file(develop::path_beside(&path));
    path
}

fn open(paths: Vec<PathBuf>) -> App {
    let mut h = harness();
    let ctx = h.ctx.clone();
    h.state_mut().open_paths(&ctx, paths);
    settle(&mut h);
    assert!(h.state().develop.is_some());
    h
}

fn window(h: &mut App) -> &mut Session {
    h.state_mut().develop.as_mut().unwrap()
}

#[test]
fn a_raw_file_opens_in_the_window_and_then_as_a_picture() {
    let path = file("one.dng");
    let mut h = open(vec![path.clone()]);
    assert!(h.state().tabs.is_empty());
    assert_eq!(window(&mut h).photo().now, Develop::raw());
    window(&mut h).now().knobs.0[EXPOSURE] = -1.0;
    settle(&mut h);
    h.get_by_label("Open").click();
    settle(&mut h);
    assert!(h.state().develop.is_none());
    let tab = h.state().tab().unwrap();
    assert_eq!(tab.name, "one.dng");
    assert!(tab.path.is_none(), "Save asks where to");
    let kept = develop::beside(&path).unwrap();
    assert_eq!(kept.knobs.0[EXPOSURE], -1.0);
    // The settings are there the next time.
    let mut h = open(vec![path]);
    assert_eq!(window(&mut h).photo().now, kept);
}

#[test]
fn cancel_writes_nothing_and_done_opens_nothing() {
    let path = file("two.dng");
    let mut h = open(vec![path.clone()]);
    window(&mut h).now().vignette[0] = -30.0;
    settle(&mut h);
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert!(develop::beside(&path).is_none() && h.state().develop.is_none());
    let mut h = open(vec![path.clone()]);
    window(&mut h).now().vignette[0] = -30.0;
    settle(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::S);
    settle(&mut h);
    h.get_by_label("Done").click();
    settle(&mut h);
    assert!(h.state().tabs.is_empty());
    assert_eq!(develop::beside(&path).unwrap().vignette[0], -30.0);
    assert_eq!(develop::snapshots_beside(&path).len(), 1);
}

#[test]
fn masks_become_channels_and_the_crop_cuts() {
    let path = file("three.dng");
    let mut h = open(vec![path]);
    let (w, hi) = window(&mut h).photo().ready().unwrap().size();
    let s = window(&mut h);
    s.take_kit(Kit::Mask);
    s.begin_mask(None, MaskKind::Luminance);
    s.now().masks[0].name = "Bright".into();
    s.now().crop = Some(Crop {
        edges: [0.0, 0.0, 0.5, 1.0],
        angle: 0.0,
    });
    settle(&mut h);
    h.get_by_label("Open with Masks").click();
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width as usize, doc.height as usize), (w / 2, hi));
    let c = &doc.channels()[0];
    assert_eq!((c.name.as_str(), c.kind), ("Bright", ChannelKind::Alpha));
}

#[test]
fn the_frame_is_dragged_and_turning_keeps_the_corners_full() {
    let path = file("four.dng");
    let spec = Spec {
        width: 480,
        height: 360,
        ..Spec::flat(30000)
    };
    std::fs::write(&path, dng(&spec)).unwrap();
    let mut h = open(vec![path]);
    h.key_press(Key::C);
    settle(&mut h);
    let (w, hi) = window(&mut h).size();
    let on = |h: &mut App, x: f32, y: f32| window(h).view.to_screen(pos2(x, y));
    let (a, b) = (on(&mut h, w, hi), on(&mut h, w * 0.75, hi * 0.5));
    common::drag_screen(&mut h, a, b);
    let c = window(&mut h).photo().now.crop.unwrap();
    assert!((c.edges[2] - 0.75).abs() < 0.03 && (c.edges[3] - 0.5).abs() < 0.03);
    assert!(c.edges[0].abs() < 1e-3);
    window(&mut h).turn_to(10.0);
    settle(&mut h);
    let turned = window(&mut h).photo().now.crop.unwrap();
    assert_eq!(turned.angle, 10.0);
    let wide = |c: Crop| c.edges[2] - c.edges[0];
    assert!(
        wide(turned) < wide(c),
        "smaller, so that no corner is empty"
    );
    window(&mut h).turn_to(0.0);
    let back = window(&mut h).photo().now.crop.unwrap();
    assert!((wide(back) - wide(c)).abs() < 0.03, "{back:?} {c:?}");
}

#[test]
fn several_files_share_settings_and_open_together() {
    let mut h = open(vec![file("a.dng"), file("b.dng"), file("c.dng")]);
    assert_eq!(window(&mut h).photos.len(), 3);
    window(&mut h).now().knobs.0[EXPOSURE] = 0.5;
    settle(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.key_press_modifiers(Modifiers::ALT, Key::S);
    settle(&mut h);
    let s = window(&mut h);
    assert!(s.photos.iter().all(|p| p.now.knobs.0[EXPOSURE] == 0.5));
    h.key_press_modifiers(Modifiers::COMMAND, Key::ArrowRight);
    settle(&mut h);
    assert_eq!(window(&mut h).at, 1);
    h.get_by_label("Open 3").click();
    settle(&mut h);
    assert_eq!(h.state().tabs.len(), 3);
}
