//! Shared helpers for UI tests.

#![allow(dead_code, clippy::unwrap_used, clippy::panic)]

pub mod dropping;
pub mod fields;
pub mod files;
pub mod layer_rows;
pub mod mouse;
pub mod panels;
pub mod picker;
pub mod refine;

#[allow(unused_imports)]
pub use fields::type_into;
#[allow(unused_imports)]
pub use panels::{click, float_panel, only_panel, only_panels, panel_menu, ticked};
#[allow(unused_imports)]
pub use picker::FixedPicker;

use std::path::PathBuf;
use std::time::Duration;

use egui::{Event, Key, Modifiers, PointerButton, pos2};
use egui_kittest::Harness;
use photogon::PhotogonApp;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::doc::PenPath;

pub type App = Harness<'static, PhotogonApp>;

pub fn harness() -> App {
    Harness::builder()
        .with_size(egui::vec2(1360.0, 860.0))
        // Real frame timing, so double clicks register.
        .with_step_dt(1.0 / 60.0)
        // No settings folder and no system clipboard: tests must never
        // touch the real ones.
        .build_eframe(|cc| {
            let mut app = PhotogonApp::with_config(&cc.egui_ctx, None);
            app.clipboard_reader = || None;
            app
        })
}

/// Steps frames until background jobs and compositing have finished.
pub fn settle(h: &mut App) {
    for _ in 0..2000 {
        h.step();
        if !h.state().is_busy() {
            h.step();
            if !h.state().is_busy() {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    panic!("the app stayed busy");
}

/// A few frames, for panels that lay themselves out over more than one pass
/// (grids) or that wait for a background thread.
pub fn frames(h: &mut App) {
    for _ in 0..6 {
        h.step();
    }
}

/// A harness with a blank white document of the given size.
pub fn with_document(width: u32, height: u32) -> App {
    let mut h = harness();
    let doc = photogon_core::Document::new(width, height, Some([255; 4]));
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    h
}

pub fn temp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

pub fn screen(h: &App, x: f32, y: f32) -> egui::Pos2 {
    h.state().tab().unwrap().view.to_screen(pos2(x, y))
}

pub fn button(h: &mut App, at: egui::Pos2, pressed: bool) {
    h.input_mut().events.push(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
}

pub fn drag(h: &mut App, from: (f32, f32), to: (f32, f32)) {
    let (a, b) = (screen(h, from.0, from.1), screen(h, to.0, to.1));
    h.input_mut().events.push(Event::PointerMoved(a));
    h.step();
    button(h, a, true);
    h.step();
    for i in 1..=4 {
        let p = a + (b - a) * (i as f32 / 4.0);
        h.input_mut().events.push(Event::PointerMoved(p));
        h.step();
    }
    button(h, b, false);
    settle(h);
}

/// A pointer drag between two screen points, in small steps.
pub fn drag_screen(h: &mut App, a: egui::Pos2, b: egui::Pos2) {
    h.input_mut().events.push(Event::PointerMoved(a));
    h.step();
    button(h, a, true);
    h.step();
    for i in 1..=5 {
        let p = a + (b - a) * (i as f32 / 5.0);
        h.input_mut().events.push(Event::PointerMoved(p));
        h.step();
    }
    button(h, b, false);
    settle(h);
}

pub fn pixel(h: &App, x: i32, y: i32) -> [u8; 4] {
    let doc = &h.state().tab().unwrap().doc;
    photogon_core::composite::render_display(doc, photogon_core::IRect::new(x, y, 1, 1))[0]
}

pub fn choose(h: &mut App, tool: Tool) {
    h.state_mut().tools.select(tool);
    h.step();
}

/// Runs a command as if chosen from a menu, then waits for any background work.
pub fn run_command(h: &mut App, command: photogon::commands::Command) {
    let ctx = h.ctx.clone();
    h.state_mut().run(&ctx, command);
    settle(h);
}

/// Types `text` into a new text layer at a canvas point and finishes it.
pub fn text_layer(h: &mut App, at: (f32, f32), text: &str) {
    use egui_kittest::kittest::Queryable;
    choose(h, Tool::Text);
    drag(h, at, at);
    h.run_steps(4);
    h.input_mut().events.push(Event::Text(text.into()));
    h.step();
    h.step();
    h.get_by_label("Done (Ctrl+Enter)").click();
    settle(h);
}

// Helpers for the path and pen tool tests.

pub fn run(h: &mut App, command: Command) {
    let ctx = h.ctx.clone();
    h.state_mut().run(&ctx, command);
    settle(h);
}

pub fn click_apart(h: &mut App, at: (f32, f32)) {
    let p = screen(h, at.0, at.1);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.input_mut().events.push(Event::PointerMoved(p));
    h.step();
    button(h, p, true);
    h.step();
    button(h, p, false);
    settle(h);
    // Keep clicks apart so that they are not read as a double click.
    h.run_steps(30);
}

/// Presses at the first point, moves through the rest and lets go.
pub fn trace(h: &mut App, points: &[(f32, f32)]) {
    let at = |h: &App, i: usize| screen(h, points[i].0, points[i].1);
    let first = at(h, 0);
    h.input_mut().events.push(Event::PointerMoved(first));
    h.step();
    button(h, first, true);
    h.step();
    for i in 1..points.len() {
        let p = at(h, i);
        h.input_mut().events.push(Event::PointerMoved(p));
        h.step();
    }
    let last = at(h, points.len() - 1);
    button(h, last, false);
    settle(h);
    h.run_steps(30);
}

pub fn paths(h: &App) -> Vec<PenPath> {
    h.state().tab().unwrap().doc.paths.clone()
}

pub fn steps(h: &App) -> usize {
    h.state().tab().unwrap().history.applied()
}

/// A closed triangle drawn with the Pen tool, then finished.
pub fn triangle(h: &mut App, a: (f32, f32), b: (f32, f32), c: (f32, f32)) {
    choose(h, Tool::Pen);
    for p in [a, b, c, a] {
        click_apart(h, p);
    }
    h.key_press(Key::Escape);
    h.run_steps(30);
}

pub fn open_paths_panel(h: &mut App) {
    only_panel(h, photogon::workspace::layout::PanelId::Paths);
}

pub const RED: [u8; 4] = [200, 10, 10, 255];

/// A transparent 200 × 150 document with a red block at (40, 30), 80 × 60.
pub fn with_block() -> App {
    let mut h = harness();
    let mut doc = photogon_core::Document::new(200, 150, None);
    doc.active_layer_mut().unwrap().write_canvas8(
        photogon_core::IRect::new(40, 30, 80, 60),
        &vec![RED; 80 * 60],
    );
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    h
}

/// The alpha of the composite at a pixel.
pub fn alpha_at(h: &App, x: i32, y: i32) -> u8 {
    pixel(h, x, y)[3]
}
