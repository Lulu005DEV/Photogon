//! Copy Merged and the Paste commands. Paste puts the pixels in the middle of
//! the selection, or of the part of the canvas on screen, as Photoshop does;
//! Paste in Place keeps them where they were copied from.

use egui::{ColorImage, Context};
use photogon_core::color::{from_f32, to_f32};
use photogon_core::select::paste::{centred, copy_merged, paste_masked};
use photogon_core::select::pixels::{self, Clip};
use photogon_core::select::{self};
use photogon_core::{Document, IRect};

use super::Command;
use crate::app::PhotogonApp;
use crate::session::Tab;

pub(super) fn color_image(clip: &Clip) -> ColorImage {
    let size = [clip.rect.w as usize, clip.rect.h as usize];
    // Other programs take it for sRGB.
    let plain = Document::empty(1, 1);
    let shown = clip
        .differs(&plain)
        .then(|| clip.for_profile_of(&plain, false));
    let clip = shown.as_ref().unwrap_or(clip);
    let bytes: Vec<u8> = clip.data.iter().flat_map(|&p| from_f32(p)).collect();
    ColorImage::from_rgba_unmultiplied(size, &bytes)
}

/// Allows for the rounding a trip through the system clipboard introduces.
fn same_image(a: &ColorImage, b: &ColorImage) -> bool {
    a.resolution() == b.resolution()
        && a.pixels().iter().zip(b.pixels()).all(|(p, q)| {
            let (p, q) = (p.to_array(), q.to_array());
            p.iter().zip(q).all(|(&x, y)| x.abs_diff(y) <= 2)
        })
}

/// A picture on the system clipboard, if there is one. The window system
/// only hands one over for Ctrl+V, so the Edit menu reads it here.
pub fn system_image() -> Option<ColorImage> {
    let image = arboard::Clipboard::new().ok()?.get_image().ok()?;
    let size = [image.width, image.height];
    (image.bytes.len() == size[0] * size[1] * 4)
        .then(|| ColorImage::from_rgba_unmultiplied(size, &image.bytes))
}

/// Takes a picture from the system clipboard as what to paste, unless it is
/// the one Photogon put there, which keeps the place it was copied from.
fn adopt(app: &mut PhotogonApp, image: &ColorImage) {
    let ours = app
        .clipboard
        .as_ref()
        .is_some_and(|c| same_image(&color_image(c), image));
    if ours {
        return;
    }
    let [w, h] = image.resolution().map(|v| v as i32);
    let (cw, ch) = app
        .tab()
        .map_or((w, h), |t| (t.doc.width as i32, t.doc.height as i32));
    let px = image.pixels().iter();
    let data = px.map(|p| to_f32(p.to_srgba_unmultiplied())).collect();
    // Its "copied" place is the middle of the canvas, for Paste in Place.
    let place = IRect::new((cw - w) / 2, (ch - h) / 2, w, h);
    app.clipboard = Some(Clip::new(place, data));
}

/// What Ctrl+V means for a window that places pictures itself. `image` is
/// what came with the keys, if anything did.
pub fn clip_to_place(app: &mut PhotogonApp, image: Option<ColorImage>) -> Option<Clip> {
    if let Some(image) = image.or_else(app.clipboard_reader) {
        adopt(app, &image);
    }
    app.clipboard.clone()
}

/// Ctrl+V with a picture on the system clipboard.
pub fn paste_image(app: &mut PhotogonApp, ctx: &Context, image: &ColorImage) {
    adopt(app, image);
    app.run(ctx, Command::Paste);
}

/// The part of the canvas on screen, or the whole canvas if none of it is.
fn visible(tab: &Tab) -> IRect {
    let canvas = tab.doc.canvas();
    let area = tab.view.area;
    if !(area.width() > 0.0 && area.height() > 0.0) {
        return canvas;
    }
    let corners = [
        area.left_top(),
        area.right_top(),
        area.left_bottom(),
        area.right_bottom(),
    ]
    .map(|p| tab.view.to_doc(p));
    let fold = |pick: fn(f32, f32) -> f32, of: fn(egui::Pos2) -> f32| {
        corners.iter().map(|&p| of(p)).fold(of(corners[0]), pick)
    };
    let (x0, x1) = (
        fold(f32::min, |p| p.x).floor(),
        fold(f32::max, |p| p.x).ceil(),
    );
    let (y0, y1) = (
        fold(f32::min, |p| p.y).floor(),
        fold(f32::max, |p| p.y).ceil(),
    );
    let seen = IRect::new(x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32);
    let seen = seen.intersect(canvas);
    if seen.is_empty() { canvas } else { seen }
}

impl PhotogonApp {
    pub(super) fn run_paste(&mut self, command: Command) {
        use Command as C;
        if let Some(image) = (self.clipboard_reader)() {
            adopt(self, &image);
        }
        let Some(clip) = self.clipboard.clone() else {
            self.notice("There is nothing to paste. Copy some pixels first.");
            return;
        };
        let Some(clip) = self.clip_for_picture(command, clip) else {
            return;
        };
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let pasted = match command {
            C::PasteInto | C::PasteOutside => {
                let outside = command == C::PasteOutside;
                let label = if outside {
                    "Paste Outside"
                } else {
                    "Paste Into"
                };
                tab.edit(label, |doc| {
                    paste_masked(doc, &clip, "Layer", outside).is_some()
                })
            }
            _ => {
                let (label, placed) = if command == C::Paste {
                    let around = select::bounds(&tab.doc).unwrap_or_else(|| visible(tab));
                    ("Paste", centred(&clip, around))
                } else {
                    ("Paste in Place", clip)
                };
                tab.edit(label, |doc| {
                    pixels::paste(doc, &placed, "Layer");
                    select::deselect(doc);
                });
                true
            }
        };
        if !pasted {
            self.status = "Make a selection to paste into first.".into();
        }
    }

    /// Copies the selected part of all visible layers together.
    pub(super) fn copy_merged(&mut self, ctx: &Context) {
        match self.tab().and_then(|t| copy_merged(&t.doc)) {
            Some(clip) => {
                ctx.copy_image(color_image(&clip));
                self.clipboard = Some(clip);
            }
            None => self.status = "There are no pixels to copy here.".into(),
        }
    }
}
