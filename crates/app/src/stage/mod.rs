//! Windows that take the whole of the program: Liquify and the like. Each
//! has the picture in the middle, its tools at the left, its settings at the
//! right and Cancel and OK below.

mod easel;
mod foot;
pub mod hdr;
pub mod large;
pub mod liquify;
pub mod plane;
pub mod refill;
mod steps;

pub use easel::Easel;

use egui::{Align2, Color32, FontId, Painter, Rect, Ui, vec2};

use crate::app::PhotogonApp;

pub enum Stage {
    Liquify(Box<liquify::Work>),
    Plane(Box<plane::Work>),
    Refill(Box<refill::Work>),
    Hdr(Box<hdr::Work>),
    Large(Box<large::Work>),
}

/// Whether a window stays.
pub(crate) enum Next {
    Keep,
    Close,
}

/// Draws the window in place of everything else. False when none is open.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui) -> bool {
    let Some(mut stage) = app.stage.take() else {
        return false;
    };
    let next = match &mut stage {
        Stage::Liquify(w) => liquify::show(app, ui, w),
        Stage::Plane(w) => plane::show(app, ui, w),
        Stage::Refill(w) => refill::show(app, ui, w),
        Stage::Hdr(w) => hdr::show(app, ui, w),
        Stage::Large(w) => large::show(app, ui, w),
    };
    if matches!(next, Next::Keep) && app.stage.is_none() {
        app.stage = Some(stage);
    }
    true
}

/// Says over a picture that it is being worked out.
fn busy(painter: &Painter) {
    let at = painter.clip_rect().left_top() + vec2(14.0, 14.0);
    let back = Rect::from_min_size(at - vec2(6.0, 4.0), vec2(84.0, 22.0));
    painter.rect_filled(back, 3.0, Color32::from_black_alpha(150));
    let font = FontId::proportional(12.0);
    painter.text(at, Align2::LEFT_TOP, "Working…", font, Color32::WHITE);
}
