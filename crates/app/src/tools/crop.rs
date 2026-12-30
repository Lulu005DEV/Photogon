//! The Crop tool: drag a box, adjust its handles, turn it, press Enter.

use egui::{Context, Rect, pos2, vec2};
use photogon_core::transform::{TurnedCrop, crop, crop_turned};

pub use super::crop_box::CropBox;
use super::crop_box::{Grip, grip_at};
use super::crop_view_move::Held;
use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// The angle, in radians, of the line from `a` to `b`, taken as the tilt of
/// something that should be level (never more than a quarter turn).
fn tilt(a: egui::Pos2, b: egui::Pos2) -> f32 {
    let mut angle = (b.y - a.y).atan2(b.x - a.x);
    let half = std::f32::consts::FRAC_PI_2;
    if angle > half {
        angle -= std::f32::consts::PI;
    } else if angle < -half {
        angle += std::f32::consts::PI;
    }
    angle
}

/// The direction from the middle of the box to `at`, on the screen.
fn direction(view: View, c: &CropBox, at: egui::Pos2) -> f32 {
    (view.to_screen(at) - view.to_screen(c.rect.center())).angle()
}

fn press(app: &mut PhotogonApp, view: View, p: Pointer) {
    let at = pos2(p.x, p.y);
    let reach = 10.0 / view.scale();
    let classic = app.tools.options.crop.classic;
    let Some(mut c) = app.tools.crop else {
        return;
    };
    c.start = c.rect;
    c.start_angle = c.angle;
    c.turn_from = direction(view, &c, at);
    if c.straighten {
        c.grip = Grip::Level;
        c.line = Some((at, at));
        app.tools.crop = Some(c);
        return;
    }
    if p.ctrl {
        c.grip = Grip::Turn;
        c.touched = true;
        app.tools.crop = Some(c);
        return;
    }
    let grip = grip_at(c.rect, c.to_local(at), reach)
        // Inside the automatic box, a drag starts a new box: moving a box
        // that already covers the whole image does nothing.
        .filter(|&grip| c.touched || grip != Grip::Move);
    let outside = !c.rect.contains(c.to_local(at));
    app.tools.crop = Some(match grip {
        Some(Grip::Move) if !classic => CropBox {
            grip: Grip::Slide(Held {
                at: view.to_screen(at),
                center: view.center,
            }),
            ..c
        },
        Some(grip) => CropBox {
            grip,
            touched: true,
            ..c
        },
        None if outside && !classic => CropBox {
            grip: Grip::Turn,
            touched: true,
            ..c
        },
        None => {
            let fresh = Rect::from_min_max(at, at);
            CropBox::new(fresh, Grip::Edge(1, 1), true)
        }
    });
}

fn drag(app: &mut PhotogonApp, view: View, p: Pointer) {
    let at = pos2(p.x, p.y);
    let anchor = pos2(app.tools.anchor.0, app.tools.anchor.1);
    let ratio = ratio_of(app);
    let classic = app.tools.options.crop.classic;
    let Some(c) = &mut app.tools.crop else {
        return;
    };
    if let Grip::Slide(held) = c.grip {
        if let Some(tab) = app.tabs.get_mut(app.current) {
            super::crop_view_move::slide(tab, c, held, view.to_screen(at));
        }
        return;
    }
    let delta = at - anchor;
    match c.grip {
        Grip::Slide(_) => {}
        Grip::Move => c.rect = c.start.translate(vec2(delta.x.round(), delta.y.round())),
        Grip::Edge(x, y) => c.resize(x, y, delta, ratio),
        Grip::Turn => {
            // Measured on the screen, where the middle of the box stays. In
            // the default mode the picture turns under a still box, so the
            // box turns the other way over the picture.
            let way = if classic != view.flip { 1.0 } else { -1.0 };
            let mut angle = c.start_angle + way * (direction(view, c, at) - c.turn_from);
            if p.shift {
                let step = 15.0f32.to_radians();
                angle = (angle / step).round() * step;
            }
            c.angle = angle.rem_euclid(std::f32::consts::TAU);
            if c.angle > std::f32::consts::PI {
                c.angle -= std::f32::consts::TAU;
            }
        }
        Grip::Level => c.line = Some((anchor, at)),
    }
}

fn release(app: &mut PhotogonApp) {
    let Some(c) = &mut app.tools.crop else {
        return;
    };
    if c.grip == Grip::Level {
        if let Some((a, b)) = c.line.take().filter(|(a, b)| a.distance(*b) > 2.0) {
            c.angle = tilt(a, b);
        }
        c.straighten = false;
    } else if !matches!(c.grip, Grip::Turn | Grip::Slide(_)) {
        c.rect = Rect::from_two_pos(c.rect.min, c.rect.max);
        if c.pixels().is_empty() {
            app.tools.crop = None;
            return;
        }
        let o = &app.tools.options.crop;
        if !o.classic && o.auto_center {
            let c = *c;
            if let Some(tab) = app.tabs.get_mut(app.current) {
                super::crop_view_move::centre(tab, &c);
            }
        }
    }
}

pub fn pointer(app: &mut PhotogonApp, ctx: &Context, view: View, p: Pointer) {
    let inside = |c: &CropBox| c.touched && c.rect.contains(c.to_local(pos2(p.x, p.y)));
    match p.phase {
        // A double-click in the box is Enter.
        Phase::Press if p.double && app.tools.crop.as_ref().is_some_and(inside) => {
            app.tools.pressed = false;
            apply(app, ctx);
        }
        Phase::Press => press(app, view, p),
        Phase::Drag => drag(app, view, p),
        Phase::Release => {
            drag(app, view, p);
            release(app);
        }
    }
}

/// The width:height the box is locked to, if it is.
pub(super) fn ratio_of(app: &PhotogonApp) -> Option<f32> {
    let size = app.tab().map(|t| (t.doc.width, t.doc.height))?;
    app.tools.options.crop.ratio_for(size)
}

/// Fits the box to the chosen ratio, about its middle.
pub fn refit(app: &mut PhotogonApp) {
    if let Some(ratio) = ratio_of(app)
        && let Some(c) = &mut app.tools.crop
    {
        c.fit_ratio(ratio);
    }
}

pub fn apply(app: &mut PhotogonApp, ctx: &Context) {
    let Some(c) = app.tools.crop.take() else {
        return;
    };
    let delete = app.tools.options.crop_delete;
    let fill = app.tools.options.crop.fill;
    let rect = c.pixels();
    let (w, h) = if c.is_turned() {
        (
            c.rect.width().round() as i32,
            c.rect.height().round() as i32,
        )
    } else {
        (rect.w, rect.h)
    };
    if !c.is_turned() && !fill && app.tab().is_some_and(|t| t.doc.canvas() == rect) {
        return;
    }
    let (label, fonts) = ("Crop", app.fonts.clone());
    if c.is_turned() || fill {
        let centre = c.rect.center();
        let area = TurnedCrop {
            centre: if c.is_turned() {
                (f64::from(centre.x), f64::from(centre.y))
            } else {
                (
                    f64::from(rect.x) + f64::from(rect.w) / 2.0,
                    f64::from(rect.y) + f64::from(rect.h) / 2.0,
                )
            },
            size: (w, h),
            angle: f64::from(c.angle),
        };
        app.edit_job(ctx, label, move |doc| {
            crop_turned(doc, area, delete, fill, &mut fonts.library())
        });
    } else {
        app.edit_job(ctx, label, move |doc| crop(doc, rect, delete));
    }
    if let Some(tab) = app.tab_mut() {
        let at = if c.is_turned() {
            pos2(w as f32 / 2.0, h as f32 / 2.0)
        } else {
            tab.view.center - vec2(rect.x as f32, rect.y as f32)
        };
        // The picture was turned under the box; it is upright again now.
        if let Some(before) = tab.view.crop_from.take() {
            tab.view.angle = before.angle();
        }
        tab.view.look_at = Some(((w.max(1) as u32, h.max(1) as u32), at));
    }
}
