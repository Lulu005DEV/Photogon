//! 0.3 Phase 9: Load Files into Stack, Auto-Align and Auto-Blend Layers.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, run_command, settle, temp_path};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::files::{FilePicker, Filter};
use photogon_core::Document;
use photogon_core::io::{self, ExportFormat};
use std::path::PathBuf;

/// Gives two pictures when asked for several.
struct Pair([PathBuf; 2]);

impl FilePicker for Pair {
    fn open(&mut self, _: Option<&eframe::Frame>) -> Option<PathBuf> {
        None
    }
    fn open_several(&mut self, _: Option<&eframe::Frame>) -> Vec<PathBuf> {
        self.0.to_vec()
    }
    fn save(&mut self, _: Option<&eframe::Frame>, _: &str, _: &[Filter]) -> Option<PathBuf> {
        None
    }
}

/// 640 × 480 of a field of boxes, starting at `left`.
fn view(name: &str, left: i32) -> PathBuf {
    let hash = |n: i32| {
        let mut v = (n as u32).wrapping_mul(0x9E37_79B9);
        v = (v ^ (v >> 15)).wrapping_mul(2_246_822_519);
        v ^ (v >> 13)
    };
    let mut plane = vec![120u8; 1200 * 480];
    for n in 0..700 {
        let pick = |k: i32, most: u32| (hash(n * 7 + k) % most) as usize;
        let (x, y) = (pick(1, 1200), pick(2, 480));
        let (w, h) = (5 + pick(3, 50), 5 + pick(4, 50));
        for j in y..(y + h).min(480) {
            plane[j * 1200 + x..j * 1200 + (x + w).min(1200)].fill(pick(5, 255) as u8);
        }
    }
    let px: Vec<[u8; 4]> = (0..640 * 480)
        .map(|i| {
            let v = plane[(i / 640) * 1200 + i % 640 + left as usize];
            [v, v, 255 - v, 255]
        })
        .collect();
    let mut doc = Document::new(640, 480, Some([255; 4]));
    let canvas = doc.canvas();
    doc.active_layer_mut().unwrap().write_canvas8(canvas, &px);
    let path = temp_path(name);
    io::export(&doc, &path, ExportFormat::Png).unwrap();
    path
}

fn loaded(align: bool, smart: bool, name: &str) -> App {
    let files = [
        view(&format!("{name}-a.png"), 0),
        view(&format!("{name}-b.png"), 260),
    ];
    let mut h = common::harness();
    h.state_mut().picker = Box::new(Pair(files));
    run_command(&mut h, Command::LoadStack);
    h.get_by_label("Browse…").click();
    settle(&mut h);
    if align {
        h.get_by_label("Attempt to Automatically Align Source Images")
            .click();
    }
    if smart {
        h.get_by_label("Create Smart Object after Loading Layers")
            .click();
    }
    h.step();
    h.get_by_label("OK").click();
    settle(&mut h);
    h
}

fn size(h: &App) -> (u32, u32) {
    let doc = &h.state().tab().unwrap().doc;
    (doc.width, doc.height)
}

#[test]
fn files_become_layers_named_after_them() {
    let h = loaded(false, false, "plain");
    let doc = &h.state().tab().unwrap().doc;
    let top = doc.layer(*doc.root().last().unwrap()).unwrap();
    assert_eq!((doc.layer_count(), size(&h)), (2, (640, 480)));
    assert_eq!(top.props.name, "plain-a.png");
}

#[test]
fn aligned_files_make_a_wider_picture_that_blends_in_one_step() {
    let mut h = loaded(true, false, "wide");
    assert!(h.state().dialog.is_none());
    assert_eq!(size(&h), (900, 480));
    let doc = &mut h.state_mut().tab_mut().unwrap();
    doc.chosen = doc.doc.root().to_vec();
    doc.doc.active = doc.chosen.last().copied();
    assert!(Command::AutoBlend.enabled(h.state()));
    run_command(&mut h, Command::AutoBlend);
    h.get_by_label("Panorama");
    h.get_by_label("OK").click();
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.layers().all(|l| l.mask.is_some()));
    run_command(&mut h, Command::Undo);
    let doc = &h.state().tab().unwrap().doc;
    assert!(doc.layers().all(|l| l.mask.is_none()));
}

#[test]
fn a_smart_stack_is_one_layer() {
    let h = loaded(false, true, "smart");
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.layer_count(), 1);
    assert!(doc.is_smart(doc.active.unwrap()));
}

#[test]
fn align_needs_two_layers_and_moves_them() {
    let mut h = loaded(false, false, "later");
    assert!(
        !Command::AutoAlign.enabled(h.state()),
        "one layer is picked"
    );
    let tab = h.state_mut().tab_mut().unwrap();
    tab.chosen = tab.doc.root().to_vec();
    tab.doc.active = tab.chosen.last().copied();
    run_command(&mut h, Command::AutoAlign);
    h.get_by_label("Reposition").click();
    h.step();
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(size(&h), (900, 480));
}
