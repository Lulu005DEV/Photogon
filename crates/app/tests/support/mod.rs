//! Helpers for tests that need their own settings and recovery folder.

#![allow(dead_code, clippy::unwrap_used)]

use std::sync::atomic::{AtomicU32, Ordering};

use egui_kittest::Harness;
use photogon::PhotogonApp;
use photogon::settings::Config;

pub type App = Harness<'static, PhotogonApp>;

/// A fresh, empty settings folder.
pub fn scratch_config(tag: &str) -> Config {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let name = format!("photogon-{tag}-{}-{n}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    Config::in_dir(dir)
}

/// An app that reads and writes the given settings folder.
pub fn harness_in(config: &Config) -> App {
    let config = config.clone();
    Harness::builder()
        .with_size(egui::vec2(1360.0, 860.0))
        .with_step_dt(1.0 / 60.0)
        .build_eframe(move |cc| PhotogonApp::with_config(&cc.egui_ctx, Some(config)))
}
