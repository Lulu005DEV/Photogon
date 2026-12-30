//! Cropping as Photoshop does by default: the box stays where it is on the
//! screen and the picture moves and turns under it. Classic Mode moves the
//! box instead. The view goes back to how it was when the cropping ends.

use egui::{Pos2, pos2};

use super::Tool;
use super::crop_box::{CropBox, Grip};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::session::Tab;

/// The view as it was before the crop changed it.
#[derive(Clone, Copy, Debug)]
pub struct Before {
    zoom: f32,
    center: Pos2,
    angle: f32,
}

impl Before {
    pub(super) fn angle(&self) -> f32 {
        self.angle
    }
}

/// The view when a drag began, and where on the screen that was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub at: Pos2,
    pub center: Pos2,
}

fn hold(tab: &mut Tab) {
    let v = &mut tab.view;
    if v.crop_from.is_none() {
        v.crop_from = Some(Before {
            zoom: v.zoom,
            center: v.center,
            angle: v.angle,
        });
    }
}

/// Moves the picture under the box: `at` is the pointer on the screen.
pub(super) fn slide(tab: &mut Tab, c: &mut CropBox, held: Held, at: Pos2) {
    hold(tab);
    let by = tab.view.moved(at - held.at);
    c.rect = c.start.translate(-by);
    tab.view.center = held.center - by;
}

/// Turns the picture so that a box at `c.angle` looks upright, about the
/// middle of the box.
pub fn level(tab: &mut Tab, c: &CropBox) {
    hold(tab);
    let Some(before) = tab.view.crop_from else {
        return;
    };
    let middle = c.rect.center();
    let spot = tab.view.to_screen(middle);
    let turn = if tab.view.flip { c.angle } else { -c.angle };
    tab.view.rotate_to(before.angle + turn);
    tab.view.center += middle - tab.view.to_doc(spot);
}

/// Puts the middle of the box in the middle of the window.
pub fn centre(tab: &mut Tab, c: &CropBox) {
    hold(tab);
    tab.view.center = c.rect.center();
}

/// Once a frame: follows a change of the angle, and puts the view back when
/// there is no crop any more.
pub fn follow(app: &mut PhotogonApp) {
    // Another picture, or this one turned or in another size, starts over.
    let now = app.tab().map(|t| (t.id, (t.doc.width, t.doc.height)));
    if app.tools.crop.is_none() || app.tools.crop_of != now {
        if app.tools.crop_of.is_some() {
            app.tools.crop = None;
        }
        app.tools.crop_of = now;
    }
    let classic = app.tools.options.crop.classic;
    let crop = app
        .tools
        .crop
        .filter(|_| app.tools.current == Tool::Crop && !classic);
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    match crop {
        Some(c) => {
            let from = tab.view.crop_from.map_or(tab.view.angle, |b| b.angle);
            let turn = if tab.view.flip { c.angle } else { -c.angle };
            let mut want = View::new(1, 1);
            want.rotate_to(from + turn);
            if (want.angle - tab.view.angle).abs() > 1e-4 {
                level(tab, &c);
            }
        }
        None => {
            if let Some(b) = tab.view.crop_from.take() {
                (tab.view.zoom, tab.view.center, tab.view.angle) = (b.zoom, b.center, b.angle);
            }
        }
    }
}

/// While Space is held during a drag, what is being drawn moves with the
/// pointer instead of changing size.
pub fn carry(app: &mut PhotogonApp, by: (f32, f32)) -> bool {
    let tools = &mut app.tools;
    let movable = match tools.current {
        Tool::RectSelect | Tool::EllipseSelect => tools.select.as_ref().is_some_and(|s| s.is_new()),
        Tool::ObjectSelect => tools.select.is_some(),
        _ if super::shaping::draws(tools.current) => {
            tools.shape_layer.is_some() || tools.shape_kept.is_some()
        }
        Tool::Crop => tools.crop.is_some_and(|c| matches!(c.grip, Grip::Edge(..))),
        _ => false,
    };
    if !movable || tools.temp_move {
        return false;
    }
    tools.anchor = (tools.anchor.0 + by.0, tools.anchor.1 + by.1);
    if let Some(c) = tools.crop.as_mut().filter(|_| tools.current == Tool::Crop) {
        c.start = c.start.translate(pos2(by.0, by.1).to_vec2());
    }
    true
}
