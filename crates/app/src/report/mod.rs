//! Help > Save Test Report: what a person who finds a problem can hand on. It
//! says what the program runs on and what went wrong in this run. It holds no
//! names of files and no pictures, and Photogon sends it nowhere.

mod machine;
mod notes;
mod plain;
mod text;
mod window;

pub use machine::Pen;
pub use notes::{listen, remember};
pub use plain::plain;
pub use text::gather;
pub use window::{ReportDialog, show};

use egui::Context;

use crate::app::PhotogonApp;

/// Looks, once a frame, for what a report will want to know: the graphics
/// card, how hard a pen presses, and trouble told in the status line.
pub fn watch(app: &mut PhotogonApp, ctx: &Context, frame: &eframe::Frame) {
    machine::see_card(frame);
    app.report.pen.hear(ctx);
    if app.status != app.report.status {
        app.report.status.clone_from(&app.status);
        if app.status.contains("ould not") {
            remember(&app.status);
        }
    }
}

/// What is known so far.
#[derive(Default)]
pub struct Watch {
    status: String,
    pub pen: Pen,
}
