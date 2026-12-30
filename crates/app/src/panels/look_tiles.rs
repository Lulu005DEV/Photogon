//! The presets of the Adjustments panel, each shown on the picture.

use std::sync::mpsc::{Receiver, channel};

use egui::{ColorImage, TextureHandle, TextureOptions, Ui, vec2};
use photogon_core::adjust::{self, looks};
use photogon_core::composite::render_look;
use photogon_core::{Document, IRect, Layer};

use crate::app::PhotogonApp;
use crate::canvas::on_screen::Colors;
use crate::widgets::picture_tile;

const PICTURE: (i32, i32) = (84, 56);

/// The pictures, and what they were made from: a tab and a history state.
#[derive(Default)]
pub struct Tiles {
    of: Option<(u64, u64)>,
    made: Vec<TextureHandle>,
    coming: Option<Receiver<Vec<ColorImage>>>,
}

/// The picture reduced by picking lines and columns from it, which is quick
/// however big it is.
pub(super) fn reduced(doc: &Document, (w, h): (i32, i32)) -> Vec<[f32; 4]> {
    let canvas = doc.canvas();
    let scale = (canvas.w as f32 / w as f32).min(canvas.h as f32 / h as f32);
    let place = |v: i32, side: i32, whole: i32| {
        let from = (whole as f32 - side as f32 * scale) / 2.0;
        ((from + (v as f32 + 0.5) * scale) as i32).clamp(0, whole - 1)
    };
    (0..h)
        .flat_map(|y| {
            let row = IRect::new(0, place(y, h, canvas.h), canvas.w, 1);
            let line = render_look(doc, row);
            (0..w)
                .map(|x| line[place(x, w, canvas.w) as usize])
                .collect::<Vec<_>>()
        })
        .collect()
}

fn pictures(doc: &Document) -> Vec<ColorImage> {
    let (w, h) = PICTURE;
    let area = IRect::new(0, 0, w, h);
    let base = reduced(doc, PICTURE);
    let colors = Colors::plain(doc);
    looks()
        .into_iter()
        .map(|look| {
            let mut doc = Document::empty(w as u32, h as u32);
            let mut layer = Layer::raster(doc.allocate_id(), "Sample");
            layer.write_canvas(area, &base);
            let id = doc.insert_top(layer);
            for a in &look.layers {
                adjust::apply_to_layer(&mut doc, id, a);
            }
            let made = doc.layer(id).map(|l| l.read_canvas(area));
            let mut made = made.unwrap_or_default();
            colors.apply(&mut made);
            let bytes: Vec<u8> = made
                .iter()
                .flat_map(|p| {
                    let clear = 0.8 * (1.0 - p[3]);
                    [0, 1, 2].map(|c| ((p[c] * p[3] + clear).clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
                })
                .collect();
            ColorImage::from_rgb([w as usize, h as usize], &bytes)
        })
        .collect()
}

impl Tiles {
    fn keep_up(&mut self, app_tab: Option<(&Document, (u64, u64))>, ui: &Ui) {
        let Some((doc, key)) = app_tab else {
            *self = Self::default();
            return;
        };
        if let Some(images) = self.coming.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.coming = None;
            self.made = images
                .into_iter()
                .map(|i| ui.ctx().load_texture("look", i, TextureOptions::LINEAR))
                .collect();
        }
        if self.of == Some(key) || self.coming.is_some() {
            return;
        }
        self.of = Some(key);
        let (tx, rx) = channel();
        let (doc, ctx) = (doc.clone(), ui.ctx().clone());
        std::thread::spawn(move || {
            // The panel may have been closed; nobody is listening then.
            let _ = tx.send(pictures(&doc));
            ctx.request_repaint();
        });
        self.coming = Some(rx);
    }
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let mut tiles = std::mem::take(&mut app.layer_panel.looks);
    let now = app.tab().map(|t| (&t.doc, (t.id, t.history.state())));
    tiles.keep_up(now, ui);
    let ready = app.tab().is_some();
    let mut picked = None;
    ui.add_enabled_ui(ready, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
            for (i, look) in looks().iter().enumerate() {
                let tip = "Adds adjustment layers you can change";
                let tile = picture_tile(ui, PICTURE, look.name, tiles.made.get(i), false);
                if tile.on_hover_text(tip).clicked() {
                    picked = Some(i);
                }
            }
        });
    });
    app.layer_panel.looks = tiles;
    if let Some(i) = picked {
        app.add_look(i);
    }
}
