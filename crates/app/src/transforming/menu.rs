//! The right-click menu while transforming.

use egui::{Button, Ui};

use super::{Mode, Only, Session, Turn, cancel, refresh};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::menus::{gutter, ticked};

/// What a chosen entry does to the session.
type Change = Box<dyn FnOnce(&mut Session)>;

const FREE: [(Only, &str); 3] = [
    (Only::Anything, "Free Transform"),
    (Only::Scale, "Scale"),
    (Only::Rotate, "Rotate"),
];

const BENDS: [(Mode, &str); 4] = [
    (Mode::Skew, "Skew"),
    (Mode::Distort, "Distort"),
    (Mode::Perspective, "Perspective"),
    (Mode::Warp, "Warp"),
];

const TURNS: [(Turn, &str); 5] = [
    (Turn::Half, "Rotate 180°"),
    (Turn::Clockwise, "Rotate 90° Clockwise"),
    (Turn::CounterClockwise, "Rotate 90° Counter Clockwise"),
    (Turn::FlipHorizontal, "Flip Horizontal"),
    (Turn::FlipVertical, "Flip Vertical"),
];

/// Shows the menu; the change is made once it is chosen.
pub fn menu(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(s) = &app.transform else {
        return;
    };
    let (mode, only) = (s.mode, s.only);
    if s.carve.is_some() {
        // The box only scales here.
        let ctx = ui.ctx().clone();
        if ui.button("Apply").clicked() {
            super::apply(app, &ctx);
            ui.close();
        } else if ui.button("Cancel").clicked() {
            cancel(app);
            ui.close();
        }
        return;
    }
    gutter(ui);
    let mut change: Option<Change> = None;
    for (job, name) in FREE {
        let on = mode == Mode::Free && only == job;
        if ticked(ui, true, on, name, Button::new(name)).clicked() {
            change = Some(Box::new(move |s| {
                s.change_mode(Mode::Free);
                s.only = job;
            }));
        }
    }
    for (to, name) in BENDS {
        if ticked(ui, true, mode == to, name, Button::new(name)).clicked() {
            change = Some(Box::new(move |s| s.change_mode(to)));
        }
    }
    content_aware(app, ui);
    let turns = !matches!(mode, Mode::Puppet | Mode::PerspectiveWarp);
    for (k, (how, name)) in TURNS.into_iter().enumerate() {
        if k == 0 || k == 3 {
            ui.separator();
        }
        if ui.add_enabled(turns, Button::new(name)).clicked() {
            change = Some(Box::new(move |s| {
                s.turn(how);
            }));
        }
    }
    if let (Some(change), Some(s)) = (change, &mut app.transform) {
        change(s);
        let ctx = ui.ctx().clone();
        refresh(app, &ctx);
        ui.close();
    }
}

/// Content-Aware Scale has a box of its own, so it takes the place of a
/// transform that has not changed anything yet.
fn content_aware(app: &mut PhotogonApp, ui: &mut Ui) {
    let command = Command::ContentAwareScale;
    let fresh = app
        .transform
        .as_ref()
        .is_some_and(|s| s.unchanged() && !s.outline && s.path.is_none());
    let can = fresh && command.enabled(app);
    let response = ui.add_enabled(can, Button::new(command.label()));
    let why = "Apply or cancel the changes so far first. It works on an ordinary pixel layer.";
    if response.on_disabled_hover_text(why).clicked() {
        cancel(app);
        let ctx = ui.ctx().clone();
        app.run(&ctx, command);
        ui.close();
    }
}
