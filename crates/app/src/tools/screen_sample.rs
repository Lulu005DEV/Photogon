//! The Eyedropper dragged out of the picture picks colours from anywhere on
//! the desktop, and the colour under the pointer is shown live.

use egui::{Context, Pos2, Rect};
use photogon_core::Rgba8;
use photogon_core::paint::sample_color;

use super::{Phase, Pointer, fill};
use crate::app::PhotogonApp;
use crate::screen::desktop_point;

impl PhotogonApp {
    /// The colour under the pointer: the desktop's while the Eyedropper is
    /// dragged out of the picture, otherwise the picture's.
    pub fn pointer_colour(&self) -> Option<Rgba8> {
        if self.screen_colour.is_some() {
            return self.screen_colour;
        }
        let (x, y) = self.tools.hover?;
        sample_color(
            &self.tab()?.doc,
            x.floor() as i32,
            y.floor() as i32,
            1,
            true,
        )
    }
}

/// Where the pointer is on the desktop, if the window's position is known.
fn desktop_under(ctx: &Context, pos: Pos2) -> Option<(i32, i32)> {
    let inner = ctx.input(|i| i.viewport().inner_rect)?;
    Some(desktop_point(
        (inner.min.x, inner.min.y),
        (pos.x, pos.y),
        ctx.pixels_per_point(),
    ))
}

/// The Eyedropper: inside the picture it samples the layers as before;
/// dragged outside `canvas` it samples whatever is on the desktop.
pub fn eyedropper(app: &mut PhotogonApp, ctx: &Context, canvas: Rect, p: Pointer) {
    let pos = ctx.input(|i| i.pointer.latest_pos());
    let outside = pos.is_some_and(|pos| !canvas.contains(pos));
    if p.phase == Phase::Release {
        app.screen_colour = None;
    }
    let Some(pos) = pos.filter(|_| outside && p.phase != Phase::Release) else {
        if p.phase != Phase::Release {
            app.screen_colour = None;
        }
        return fill::eyedropper(app, p);
    };
    pick_from_desktop(app, desktop_under(ctx, pos), p.alt);
}

/// Takes the colour at `point` on the desktop (physical pixels) as the
/// foreground, or as the background with `alt`. Without a point, or when
/// the desktop cannot be read, it says so.
pub fn pick_from_desktop(app: &mut PhotogonApp, point: Option<(i32, i32)>, alt: bool) {
    match point.and_then(|(x, y)| (app.screen_sampler)(x, y)) {
        Some(c) => {
            app.screen_colour = Some(c);
            if alt {
                app.background = c;
            } else {
                app.foreground = c;
            }
        }
        None => {
            app.screen_colour = None;
            app.status = "Picking colors outside the picture needs Windows.".into();
        }
    }
}
