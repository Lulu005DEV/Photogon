//! Camera Raw: a window of its own for developing raw photos and, as a
//! filter, any layer. The engine is `photogon_core::develop`; here are the
//! picture, the tools and the panels.

mod bar;
mod basic;
mod board;
mod canvas;
mod crop;
mod crop_drag;
mod crop_panel;
mod curve;
mod detail;
mod draw;
mod film;
mod finding;
mod finish;
mod grading;
mod keys;
mod looks;
mod mask_canvas;
mod mask_draw;
mod mask_panel;
mod mask_shape;
mod masks;
mod mixer;
mod open;
mod photo;
mod picks;
mod repair_panel;
mod repairs;
mod rows;
mod scopes;
mod session;
mod side;
mod work;

pub use masks::Kind as MaskKind;
pub use open::{begin_filter, begin_raws};
pub use session::{Compare, Goal, Kit, Photo, Pick, Session};

use egui::{CentralPanel, Frame, Panel, Ui};

use crate::app::PhotogonApp;
use crate::theme;

/// Which button at the bottom was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Cancel,
    /// OK, for the filter.
    Apply,
    /// Keeps the settings beside the raw files and opens nothing.
    Done,
    Open {
        masks: bool,
    },
}

/// Draws the window in place of everything else. False when it is not open.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui) -> bool {
    if app.develop.is_none() {
        return false;
    }
    let ctx = ui.ctx().clone();
    let mut answer = keys::keys(app, &ctx);
    let dir = app.config.as_ref().map(|c| c.dir().to_path_buf());
    if let Some(s) = app.develop.as_mut() {
        let bottom = Panel::bottom("camera-raw-bar").exact_size(38.0);
        answer = answer.or(bottom.show(ui, |ui| bar::bottom(s, ui)).inner);
        Panel::right("camera-raw-tools")
            .exact_size(44.0)
            .resizable(false)
            .show(ui, |ui| bar::tools(s, ui));
        Panel::right("camera-raw-side")
            .default_size(318.0)
            .size_range(280.0..=460.0)
            .show(ui, |ui| side::show(s, dir.as_deref(), ui));
        if s.strip && s.photos.len() > 1 {
            Panel::bottom("camera-raw-film")
                .exact_size(104.0)
                .show(ui, |ui| film::show(s, ui));
        }
    }
    let area = CentralPanel::default()
        .frame(Frame::NONE.fill(theme::surround()))
        .show(ui, |ui| canvas::show(app, ui))
        .inner;
    grading::load(app);
    finding::pump(app, &ctx);
    if let Some(s) = app.develop.as_mut()
        && !ctx.input(|i| i.pointer.any_down())
    {
        s.photo_mut().settle();
    }
    open::pump(app, &ctx);
    work::pump(app, &ctx, area);
    if let Some(answer) = answer {
        finish::finish(app, &ctx, answer);
    }
    true
}
