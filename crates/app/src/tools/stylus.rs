//! What a real pen tells beyond where it is and how hard it presses: its
//! lean, its turn, its wheel, and which end is down.

use egui::{Context, Id};
use photogon_core::paint::{BrushSettings, Pen};

use super::{Pointer, Tool};
use crate::app::PhotogonApp;

/// The pen as it was last heard of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stylus {
    pub pen: Pen,
    /// The end with the eraser points at the tablet.
    pub eraser: bool,
}

fn key() -> Id {
    Id::unique("photogon-stylus")
}

/// Keeps what a pen tells now; `None` once it is out of reach.
pub fn hear(ctx: &Context, heard: Option<Stylus>) {
    ctx.data_mut(|d| d.insert_temp(key(), heard));
}

pub fn now(ctx: &Context) -> Option<Stylus> {
    ctx.data(|d| d.get_temp(key())).flatten()
}

impl Pointer {
    /// What a brush is to paint with here: the pen and the brush's pose.
    pub fn held(&self, brush: &BrushSettings) -> Pen {
        let pressure = brush.pose.pressure(self.pen.then_some(self.pressure));
        brush.pose.held(Pen {
            pressure,
            ..self.stylus
        })
    }
}

/// The eraser end is the Eraser, for as long as it is turned to the tablet.
pub fn turn_over(app: &mut PhotogonApp, ctx: &Context) {
    let over = now(ctx).is_some_and(|s| s.eraser);
    if app.tools.pressed {
        return;
    }
    if over && app.tools.turned_from.is_none() && app.tools.current != Tool::Eraser {
        app.tools.turned_from = Some(app.tools.current);
        app.tools.select(Tool::Eraser);
    } else if !over && let Some(tool) = app.tools.turned_from.take() {
        // Unless another tool was chosen meanwhile.
        if app.tools.current == Tool::Eraser {
            app.tools.select(tool);
        }
    }
    app.sync_brush();
}

/// A pointer that is no pen.
pub(super) const MOUSE: Pen = Pen {
    pressure: 1.0,
    tilt: None,
    rotation: None,
    wheel: None,
};
