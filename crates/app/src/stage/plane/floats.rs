//! What floats over the picture in Vanishing Point: pasting it, reading it from
//! a file, and pulling it by its handles.

use super::Work;
use crate::app::PhotogonApp;
use egui::{Context, Event, Key};
use photogon_core::depth::Px;
use photogon_core::vanish::{Float, Picture};
use photogon_core::{Document, composite::render, io};
use std::path::Path;

/// The eight handles round a float, from -1 to 1.
pub(super) const HANDLES: [(i8, i8); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
];

pub(super) fn handle(f: &Float, (x, y): (i8, i8)) -> (f64, f64) {
    f.place(f64::from(x) * 0.5 + 0.5, f64::from(y) * 0.5 + 0.5)
}

/// Pulls a handle of a float to a place on the sheet. The other side stays,
/// or with Alt the middle.
pub(super) fn size(f: &mut Float, (x, y): (i8, i8), to: (f64, f64), (even, about): (bool, bool)) {
    let still = if about { f.center } else { handle(f, (-x, -y)) };
    let (sin, cos) = f.angle.to_radians().sin_cos();
    let (dx, dy) = (to.0 - still.0, to.1 - still.1);
    let (a, b) = (dx * cos + dy * sin, -dx * sin + dy * cos);
    let twice = if about { 2.0 } else { 1.0 };
    let mut wide = if x == 0 {
        f.size.0
    } else {
        (a * f64::from(x) * twice).max(1.0)
    };
    let mut tall = if y == 0 {
        f.size.1
    } else {
        (b * f64::from(y) * twice).max(1.0)
    };
    if even && x != 0 && y != 0 {
        let by = (wide / f.size.0).max(tall / f.size.1);
        (wide, tall) = (f.size.0 * by, f.size.1 * by);
    }
    f.size = (wide, tall);
    if !about {
        let (a, b) = (f64::from(x) * wide / 2.0, f64::from(y) * tall / 2.0);
        f.center = (still.0 + a * cos - b * sin, still.1 + a * sin + b * cos);
    }
}

/// Ctrl+V: what is on the clipboard floats over the planes.
pub(super) fn pasting(app: &mut PhotogonApp, w: &mut Work, ctx: &Context) {
    let mut image = None;
    let mut asked = false;
    ctx.input(|i| {
        for e in &i.events {
            match e {
                Event::Paste(_) => asked = true,
                Event::PasteImage(p) => (asked, image) = (true, Some(p.clone())),
                Event::Key {
                    key: Key::V,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command => asked = true,
                _ => {}
            }
        }
    });
    if !asked {
        return;
    }
    let image = image.map(|p| (*p).clone());
    match crate::commands::clip_to_place(app, image) {
        Some(clip) => w.drop_in(Picture {
            w: clip.rect.w as usize,
            h: clip.rect.h as usize,
            px: clip.data,
        }),
        None => w.note = "There is no picture on the clipboard.",
    }
}

pub(super) fn whole(doc: &Document) -> Picture {
    let px: Vec<Px> = render(doc, doc.canvas());
    Picture {
        w: doc.width as usize,
        h: doc.height as usize,
        px,
    }
}

pub(super) fn read(path: &Path) -> Result<Picture, String> {
    let loaded = io::open(path).map_err(|e| e.to_string())?;
    Ok(whole(&loaded.doc))
}

/// Answers the button for a file.
pub(super) fn loading(app: &mut PhotogonApp, w: &mut Work) {
    if !std::mem::take(&mut w.load) {
        return;
    }
    let Some(path) = app.picker.open(None) else {
        return;
    };
    match read(&path) {
        Ok(picture) => w.drop_in(picture),
        Err(why) => app.warn("Could not use that file", vec![why]),
    }
}
