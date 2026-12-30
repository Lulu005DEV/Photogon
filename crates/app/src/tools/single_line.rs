//! Single Row and Single Column Marquee: one click selects a pixel-wide line
//! across the whole picture.

use egui::Context;
use photogon_core::IRect;
use photogon_core::select;

use super::selecting::{commit, operation};
use super::{Phase, Pointer, Tool};
use crate::app::PhotogonApp;

pub fn click(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    if p.phase != Phase::Press {
        return;
    }
    let (op, _) = operation(app, p);
    let row = app.tools.current == Tool::SingleRow;
    let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
    commit(app, ctx, op, move |doc| {
        let canvas = doc.canvas();
        let line = if row {
            IRect::new(0, y, canvas.w, 1)
        } else {
            IRect::new(x, 0, 1, canvas.h)
        };
        select::rectangle(line, canvas)
    });
}
