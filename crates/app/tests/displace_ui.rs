//! 0.3 Phase 18.8: Displace with a map of one's own.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::PathBuf;

use common::{settle, temp_path};
use egui_kittest::kittest::Queryable;
use photogon::files::{FilePicker, Filter};
use photogon_core::filter::fx::FxKind;
use photogon_core::io::{self, ExportFormat};
use photogon_core::{Document, Rgba8};

/// Gives this picture when asked for one.
struct One(PathBuf);

impl FilePicker for One {
    fn open(&mut self, _: Option<&eframe::Frame>) -> Option<PathBuf> {
        Some(self.0.clone())
    }
    fn save(&mut self, _: Option<&eframe::Frame>, _: &str, _: &[Filter]) -> Option<PathBuf> {
        None
    }
}

#[test]
fn displace_asks_for_its_map() {
    let map = Document::new(4, 4, Some([178, 128, 0, 255]));
    let path = temp_path("map.png");
    io::export(&map, &path, ExportFormat::Png).unwrap();
    let mut doc = Document::new(200, 100, Some([255; 4]));
    let px: Vec<Rgba8> = (0..200 * 100)
        .map(|i| [(i % 200) as u8, 0, 0, 255])
        .collect();
    let canvas = doc.canvas();
    doc.active_layer_mut().unwrap().write_canvas8(canvas, &px);
    let mut h = common::harness();
    h.state_mut().new_untitled(doc);
    h.state_mut().picker = Box::new(One(path));
    h.step();
    let ctx = h.ctx.clone();
    h.state_mut().run_fx(&ctx, FxKind::Displace);
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    h.get_by_label("Choose a picture to be the map first.");
    h.get_by_label("Choose…").click();
    settle(&mut h);
    h.get_by_label("map.png");
    h.get_by_label("OK").click();
    settle(&mut h);
    // 50 * 10 %, to the side only.
    assert_eq!(common::pixel(&h, 100, 50), [105, 0, 0, 255]);
}
