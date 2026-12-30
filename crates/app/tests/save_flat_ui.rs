//! 0.3 Phase 9: a flat picture is saved back to its own file with the
//! options of its format, and Save for Web.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, FixedPicker, pixel, run_command, settle, temp_path, with_document};
use egui::Role;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::settings::WebKind;
use photogon_core::io::{self, ExportFormat, SaveKind};
use photogon_core::{Document, IRect};
use std::path::{Path, PathBuf};

/// A 640 × 480 file with a soft picture in it.
fn file(name: &str, format: ExportFormat) -> PathBuf {
    let mut doc = Document::new(640, 480, Some([255; 4]));
    let px: Vec<[u8; 4]> = (0..640 * 480)
        .map(|i| [(i % 640 / 3) as u8, (i / 640 / 2) as u8, 90, 255])
        .collect();
    let canvas = doc.canvas();
    doc.active_layer_mut().unwrap().write_canvas8(canvas, &px);
    let path = temp_path(name);
    io::export(&doc, &path, format).unwrap();
    path
}

fn open(h: &mut App, path: &Path) {
    let ctx = h.ctx.clone();
    h.state_mut().open_path(&ctx, path.to_owned());
    settle(h);
}

/// Puts a red square on the active layer, as one step.
fn mark(h: &mut App) {
    let tab = h.state_mut().tab_mut().unwrap();
    tab.edit("Mark", |doc| {
        let rect = IRect::new(100, 100, 80, 80);
        let layer = doc.active_layer_mut().unwrap();
        layer.write_canvas8(rect, &[[230, 20, 20, 255]; 6400]);
    });
    settle(h);
}

fn red(path: &Path) -> bool {
    let back = io::open(path).unwrap().doc;
    let p = back.active_layer().unwrap().pixel8(140, 140);
    p[0] > 200 && p[1] < 60
}

#[test]
fn ctrl_s_writes_a_jpeg_back_and_asks_for_its_options_once() {
    let path = file("back.jpg", ExportFormat::Jpeg(95));
    let mut h = common::harness();
    open(&mut h, &path);
    assert_eq!(h.state().tab().unwrap().path.as_deref(), Some(&*path));
    mark(&mut h);
    run_command(&mut h, Command::Save);
    settle(&mut h);
    h.get_by_label("JPEG Options");
    h.get_by_label("Progressive").click();
    h.step();
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(red(&path), "the file holds the change");
    assert!(!h.state().tab().unwrap().modified());
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.windows(2).any(|w| w == [0xFF, 0xC2]), "progressive");
    // The second time it is written straight away.
    mark(&mut h);
    run_command(&mut h, Command::Save);
    settle(&mut h);
    assert!(h.state().dialog.is_none());
    assert!(!h.state().tab().unwrap().modified());
}

#[test]
fn cancel_leaves_the_file_and_the_tab_as_they_are() {
    let path = file("cancel.png", ExportFormat::Png);
    let before = std::fs::read(&path).unwrap();
    let mut h = common::harness();
    open(&mut h, &path);
    mark(&mut h);
    run_command(&mut h, Command::Save);
    settle(&mut h);
    h.get_by_label("PNG Format Options");
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert!(h.state().tab().unwrap().modified());
}

#[test]
fn a_picture_with_layers_asks_where_to_and_keeps_the_flat_file() {
    let path = file("layers.jpg", ExportFormat::Jpeg(95));
    let before = std::fs::read(&path).unwrap();
    let project = temp_path("layers.photogon");
    let _ = std::fs::remove_file(&project);
    let mut h = common::harness();
    open(&mut h, &path);
    run_command(&mut h, Command::NewLayer);
    mark(&mut h);
    h.state_mut().picker = Box::new(FixedPicker(project.clone()));
    run_command(&mut h, Command::Save);
    settle(&mut h);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(io::open(&project).unwrap().doc.layer_count(), 2);
    assert_eq!(h.state().tab().unwrap().path.as_deref(), Some(&*project));
}

#[test]
fn revert_works_for_a_flat_file() {
    let path = file("revert.png", ExportFormat::Png);
    let mut h = common::harness();
    open(&mut h, &path);
    let was = pixel(&h, 140, 140);
    mark(&mut h);
    assert_ne!(pixel(&h, 140, 140), was);
    run_command(&mut h, Command::Revert);
    settle(&mut h);
    assert_eq!(pixel(&h, 140, 140), was);
}

#[test]
fn a_copy_can_be_any_kind_of_file() {
    let mut h = with_document(640, 480);
    run_command(&mut h, Command::NewLayer);
    mark(&mut h);
    let copy = temp_path("copy.jpg");
    let _ = std::fs::remove_file(&copy);
    h.state_mut().picker = Box::new(FixedPicker(copy.clone()));
    run_command(&mut h, Command::SaveCopy);
    settle(&mut h);
    assert!(
        matches!(&h.state().dialog, Some(Dialog::SaveOptions(d)) if d.target.kind == SaveKind::Jpeg)
    );
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(red(&copy));
    let tab = h.state().tab().unwrap();
    assert!(
        tab.path.is_none() && tab.modified(),
        "the tab stays as it was"
    );
}

#[test]
fn save_for_web_shows_the_file_and_writes_it() {
    let path = file("web.png", ExportFormat::Png);
    let gif = temp_path("web.gif");
    let _ = std::fs::remove_file(&gif);
    let mut h = common::harness();
    open(&mut h, &path);
    run_command(&mut h, Command::SaveForWeb);
    if let Some(Dialog::Web(d)) = &mut h.state_mut().dialog {
        d.job.delay = 0.0;
        d.set.kind = WebKind::Gif;
        (d.set.colors, d.set.dither) = (16, false);
        d.size = (320, 240);
    }
    settle_job(&mut h);
    let Some(Dialog::Web(d)) = &h.state().dialog else {
        unreachable!("the window is open");
    };
    let done = d.job.done.as_ref().unwrap();
    assert_eq!((done.width, done.height), (320, 240));
    let mut colors: Vec<[u8; 4]> = done.pixels.clone();
    colors.sort_unstable();
    colors.dedup();
    assert!(colors.len() <= 16, "{} colors", colors.len());
    let bytes = done.bytes;
    h.state_mut().picker = Box::new(FixedPicker(gif.clone()));
    h.get_by_role_and_label(Role::Button, "Save…").click();
    settle(&mut h);
    assert_eq!(std::fs::metadata(&gif).unwrap().len() as usize, bytes);
    assert_eq!(h.state().settings.web.colors, 16, "kept for next time");
}

/// Steps until the preview's file has been made.
fn settle_job(h: &mut App) {
    for _ in 0..600 {
        h.step();
        if let Some(Dialog::Web(d)) = &h.state().dialog
            && !d.job.busy()
            && d.job.done.as_ref().is_some_and(|r| r.width == 320)
        {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    unreachable!("the preview took too long");
}
