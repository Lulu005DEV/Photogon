//! Small pictures of what each action does to the picture in front.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use egui::{ColorImage, TextureHandle, TextureOptions, Ui};
use photogon_core::automate::Action;
use photogon_core::composite::render_display;
use photogon_core::{Document, IRect};

use crate::canvas::on_screen::Colors;
use crate::fonts::Fonts;

/// The longer side of a sample, in pixels.
const SIDE: i32 = 240;

/// The samples, and what they were made from.
#[derive(Default)]
pub struct Samples {
    of: Option<(u64, u64)>,
    actions: Vec<Action>,
    made: Vec<TextureHandle>,
    coming: Option<Receiver<Vec<ColorImage>>>,
}

fn made(doc: &Document, actions: &[Action], fonts: &Fonts) -> Vec<ColorImage> {
    let canvas = doc.canvas();
    let by = (SIDE as f32 / canvas.w.max(canvas.h) as f32).min(1.0);
    let side = |v: i32| ((v as f32 * by).round() as i32).max(1);
    let size = (side(canvas.w), side(canvas.h));
    let base = super::look_tiles::reduced(doc, size);
    let shared = fonts.shared();
    let of = |a: &Action| {
        let doc = a.sample(&base, size, by, &shared);
        let all = doc.canvas();
        // An action may have made it large.
        let fits = all.w <= 4 * SIDE && all.h <= 4 * SIDE;
        let area = if fits {
            all
        } else {
            IRect::new(0, 0, SIDE, SIDE)
        };
        let mut px = render_display(&doc, area);
        Colors::plain(&doc).bytes(&mut px);
        let bytes: Vec<u8> = px
            .iter()
            .flat_map(|p| {
                let a = u32::from(p[3]);
                let on = |c: u8| ((u32::from(c) * a + 200 * (255 - a)) / 255) as u8;
                [on(p[0]), on(p[1]), on(p[2])]
            })
            .collect();
        ColorImage::from_rgb([area.w as usize, area.h as usize], &bytes)
    };
    actions.iter().map(of).collect()
}

impl Samples {
    /// Makes them again when the picture or the actions changed.
    pub fn keep_up(
        &mut self,
        ui: &Ui,
        tab: Option<(&Document, (u64, u64))>,
        actions: &[Action],
        fonts: &Fonts,
    ) {
        let Some((doc, key)) = tab else {
            *self = Self::default();
            return;
        };
        if let Some(images) = self.coming.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.coming = None;
            let load = |i| ui.ctx().load_texture("action", i, TextureOptions::LINEAR);
            self.made = images.into_iter().map(load).collect();
        }
        let same = self.of == Some(key) && self.actions == actions;
        if same || self.coming.is_some() || actions.is_empty() {
            return;
        }
        (self.of, self.actions) = (Some(key), actions.to_vec());
        let (tx, rx) = channel();
        let (doc, ctx) = (doc.clone(), ui.ctx().clone());
        let (actions, fonts) = (self.actions.clone(), Arc::new(fonts.clone()));
        std::thread::spawn(move || {
            // The panel may have been closed; nobody is listening then.
            let _ = tx.send(made(&doc, &actions, &fonts));
            ctx.request_repaint();
        });
        self.coming = Some(rx);
    }

    /// The sample of an action, unless the list changed since.
    pub fn get(&self, i: usize, action: &Action) -> Option<&TextureHandle> {
        (self.actions.get(i) == Some(action)).then(|| self.made.get(i))?
    }
}
