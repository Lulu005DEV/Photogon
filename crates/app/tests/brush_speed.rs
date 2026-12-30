//! 0.3 Phase 19.7: how long a stroke takes from the hand to the picture that
//! goes to the graphics card: a 300 px brush on 24 megapixels.
//!
//! `cargo test --release -p photogon --test brush_speed -- --nocapture`
//! prints the times. The limit only holds for a release build; what the
//! graphics card and the screen add is not in it.

#![allow(clippy::unwrap_used)]

mod common;

use std::time::{Duration, Instant};

use common::{choose, screen, settle};
use egui::Event;
use photogon::tools::Tool;
use photogon_core::paint::{BrushSettings, TipKind};
use photogon_core::{Document, IRect, Layer};

const WIDE: u32 = 6000;
const HIGH: u32 = 4000;

/// 24 megapixels with something in them, and a second layer to paint on.
fn picture() -> Document {
    let mut doc = Document::new(WIDE, HIGH, Some([255; 4]));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in (0..HIGH as i32).step_by(500) {
        let rect = IRect::new(0, y, WIDE as i32, 250);
        let row: Vec<[f32; 4]> = (0..rect.area())
            .map(|i| {
                let x = (i as u32 % WIDE) as f32 / WIDE as f32;
                [x, 0.5, 1.0 - x, 1.0]
            })
            .collect();
        layer.pixels.write_rect(rect, &row);
    }
    let top = doc.allocate_id();
    doc.insert_top(Layer::raster(top, "Paint"));
    doc
}

/// The times of a stroke of 80 moves, 36 px of the picture each: from the
/// move to the new pixels lying ready for the screen.
fn times(h: &mut common::App, brush: BrushSettings, y: f32) -> Vec<Duration> {
    h.state_mut().tools.options.brush = brush;
    let at = |h: &common::App, n: usize| {
        let turn = (n as f32 * 0.25).sin() * 400.0;
        screen(h, 1500.0 + n as f32 * 36.0, y + turn)
    };
    let start = at(h, 0);
    h.hover_at(start);
    h.step();
    common::button(h, start, true);
    h.step();
    let mut all = Vec::new();
    for n in 1..=80 {
        let to = at(h, n);
        let from = Instant::now();
        h.input_mut().events.push(Event::PointerMoved(to));
        h.step();
        // Mostly the first frame has it already.
        while h.state().tab().unwrap().cache.is_behind() {
            h.step();
        }
        all.push(from.elapsed());
        // Tiles out of view are drawn afterwards, as they would be between
        // two moves of a hand.
        let until = Instant::now() + Duration::from_millis(30);
        while h.state().renderer.is_busy() && Instant::now() < until {
            std::thread::sleep(Duration::from_micros(200));
            h.step();
        }
    }
    let end = at(h, 80);
    common::button(h, end, false);
    settle(h);
    all
}

#[test]
fn a_300_px_brush_keeps_up_on_24_megapixels() {
    let mut h: common::App = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_eframe(|cc| photogon::PhotogonApp::with_config(&cc.egui_ctx, None));
    h.state_mut().new_untitled(picture());
    settle(&mut h);
    choose(&mut h, Tool::Brush);
    let soft = BrushSettings {
        size: 300.0,
        hardness: 0.0,
        ..BrushSettings::default()
    };
    let hard = BrushSettings {
        hardness: 1.0,
        ..soft
    };
    let mut smooth = soft;
    smooth.smoothing = 0.1;
    let mut hair = soft;
    hair.tip = TipKind::Bristle;
    let kinds = [
        ("soft", soft),
        ("hard", hard),
        ("smoothed 10%", smooth),
        ("bristles", hair),
    ];
    for (n, (name, brush)) in kinds.into_iter().enumerate() {
        let mut all = times(&mut h, brush, 1000.0 + n as f32 * 600.0);
        all.sort();
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let (middle, most) = (ms(all[all.len() / 2]), ms(all[all.len() * 95 / 100]));
        println!("{name}: half of the moves within {middle:.1} ms, 95 of 100 within {most:.1} ms");
        if !cfg!(debug_assertions) {
            assert!(middle < 20.0, "{name}: {middle:.1} ms");
        }
    }
}
