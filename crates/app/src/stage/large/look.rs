//! What a filter makes of the picture, worked out on a copy that is small
//! enough to keep up, away from the window's own thread.

use std::sync::Arc;

use egui::{Color32, ColorImage, Context, Rect, TextureHandle, TextureOptions, pos2, vec2};
use photogon_core::composite::render_look;
use photogon_core::filter::window::Large;
use photogon_core::transform::{Method, scale_image};
use photogon_core::{Document, LayerId};

use super::put;
use crate::app::PhotogonApp;
use crate::canvas::on_screen::Colors;
use crate::stage::Stage;
use crate::stage::easel::Shown;

/// The longest side of the copy.
const SIDE: u32 = 1400;

pub struct Look {
    doc: Document,
    colors: Colors,
    small: Option<Arc<Document>>,
    /// The picture as it was, and with the filter.
    before: Option<TextureHandle>,
    after: Option<TextureHandle>,
    stale: bool,
    running: bool,
    pub preview: bool,
}

fn image(doc: &Document, colors: &Colors) -> ColorImage {
    let c = doc.canvas();
    let px = colors.pixels(render_look(doc, c));
    ColorImage::new([c.w as usize, c.h as usize], px)
}

impl Look {
    pub fn new(doc: Document, colors: Colors) -> Self {
        Self {
            doc,
            colors,
            small: None,
            before: None,
            after: None,
            stale: true,
            running: false,
            preview: true,
        }
    }

    /// It has to be worked out again.
    pub fn touch(&mut self) {
        self.stale = true;
    }

    pub fn is_busy(&self) -> bool {
        self.stale || self.running
    }

    /// Works out the newest settings, one run at a time.
    pub fn pump(
        &mut self,
        app: &mut PhotogonApp,
        ctx: &Context,
        (layer, edits): (LayerId, Option<usize>),
        work: &Large,
    ) {
        if !self.stale || self.running {
            return;
        }
        (self.stale, self.running) = (false, true);
        let (doc, small, work) = (self.doc.clone(), self.small.clone(), work.clone());
        let (fonts, own) = (app.fonts.clone(), ctx.clone());
        let colors = self.colors.clone();
        app.jobs.spawn(ctx, work.name(), move || {
            let first = small.is_none();
            let small = small.unwrap_or_else(|| {
                let mut copy = doc.clone();
                let long = doc.width.max(doc.height);
                if long > SIDE {
                    let side = |v: u32| (v * SIDE / long).max(1);
                    let size = (side(doc.width), side(doc.height));
                    let mut library = fonts.library();
                    scale_image(&mut copy, size, Method::Bilinear, true, &mut library);
                }
                Arc::new(copy)
            });
            let before = first.then(|| image(&small, &colors));
            let by = small.width as f32 / doc.width.max(1) as f32;
            let mut with = Document::clone(&small);
            put(&mut with, layer, edits, work.scaled(by));
            let after = image(&with, &colors);
            Box::new(move |app: &mut PhotogonApp| {
                let Some(Stage::Large(w)) = &mut app.stage else {
                    return;
                };
                let load = |name: &str, i| own.load_texture(name, i, TextureOptions::LINEAR);
                w.look.running = false;
                w.look.small = Some(small);
                if let Some(before) = before {
                    w.look.before = Some(load("large-before", before));
                }
                w.look.after = Some(load("large-after", after));
            })
        });
    }

    pub fn draw(&self, shown: &Shown, size: (f32, f32)) {
        let look = if self.preview {
            self.after.as_ref().or(self.before.as_ref())
        } else {
            self.before.as_ref()
        };
        if let Some(t) = look {
            let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0, size.1));
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            let to = shown.on_screen(whole);
            shown.painter.image(t.id(), to, uv, Color32::WHITE);
        }
        if self.is_busy() {
            crate::stage::busy(&shown.painter);
        }
    }
}
