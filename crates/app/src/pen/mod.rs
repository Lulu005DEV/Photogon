//! A real pen. The window library tells where it is and how hard it presses,
//! but not how it leans, how it is turned, what its wheel does or which end
//! is down. On Windows those come from Windows Ink through the `octotablet`
//! crate, which keeps all that is not safe Rust out of Photogon's own code.
//!
//! UNTESTED with a real pen: no tablet has been near this code. What it does
//! with the words of one is tested with made-up words.

mod heard;
#[cfg(windows)]
mod ink;

pub use heard::{Heard, Word};

use egui::{Context, Event};

use crate::app::PhotogonApp;

/// The pen's connection, made when a pen is first used.
#[derive(Default)]
pub struct PenLink {
    heard: Heard,
    #[cfg(windows)]
    ink: ink::Ink,
}

/// True when a pen or a finger that knows how hard it presses is in use.
#[cfg(windows)]
fn touched(ctx: &Context) -> bool {
    ctx.input(|i| {
        let presses = |e: &Event| matches!(e, Event::Touch { force: Some(_), .. });
        i.events.iter().any(presses)
    })
}

/// Hears what the pen has said since the last frame.
#[cfg(windows)]
pub fn listen(app: &mut PhotogonApp, ctx: &Context, frame: &eframe::Frame) {
    if !app.settings.view.pen_lean {
        app.pen.ink.stop();
        return crate::tools::stylus::hear(ctx, None);
    }
    if touched(ctx) {
        app.pen.ink.start(frame);
    }
    let link = &mut app.pen;
    if link.ink.words(|word| link.heard.take(word)) {
        crate::tools::stylus::hear(ctx, link.heard.now());
        // A pen that hovers moves no mouse on every tablet.
        ctx.request_repaint();
    }
}

/// Elsewhere there is nothing to listen to yet.
#[cfg(not(windows))]
pub fn listen(app: &mut PhotogonApp, _ctx: &Context, _frame: &eframe::Frame) {
    let _: Option<Event> = None;
    let _ = app.pen.heard.now();
}
