//! Other layers behind or over the picture while it is bent.

use egui::{Color32, Painter, Rect, TextureHandle, TextureOptions, Ui, pos2};
use photogon_core::LayerId;
use photogon_core::composite::render_look;

use super::Work;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Behind {
    #[default]
    Behind,
    InFront,
    /// Half of each.
    Blend,
}

#[derive(Default)]
pub struct Backdrop {
    pub on: bool,
    /// One layer, or all of them.
    pub layer: Option<LayerId>,
    pub how: Behind,
    /// Percent.
    pub opacity: f32,
    made: Option<(Option<LayerId>, TextureHandle)>,
}

impl Backdrop {
    pub(super) fn in_front(&self) -> bool {
        self.on && self.how != Behind::Behind
    }

    /// How strong the bent picture itself is drawn.
    pub(super) fn over(&self) -> f32 {
        if self.on && self.how == Behind::Behind {
            1.0 - self.opacity / 100.0
        } else {
            1.0
        }
    }
}

/// The longest side of the backdrop.
const SIDE: usize = 2048;

fn picture(w: &Work) -> egui::ColorImage {
    let mut doc = w.doc.clone();
    if let Some(id) = w.backdrop.layer {
        doc.show_only(id);
    }
    let canvas = doc.canvas();
    let pixels = render_look(&doc, canvas);
    let (cw, ch) = (canvas.w as usize, canvas.h as usize);
    let step = cw.max(ch).div_ceil(SIDE).max(1);
    let (pw, ph) = (cw.div_ceil(step), ch.div_ceil(step));
    let one = |i: usize| pixels[i / pw * step * cw + i % pw * step];
    let small = (0..pw * ph).map(one).collect();
    egui::ColorImage::new([pw, ph], w.colors.pixels(small))
}

pub(super) fn draw(ui: &Ui, w: &mut Work, painter: &Painter, whole: Rect) {
    if !w.backdrop.on {
        return;
    }
    let want = w.backdrop.layer;
    if w.backdrop.made.as_ref().is_none_or(|m| m.0 != want) {
        let image = picture(w);
        let texture = ui
            .ctx()
            .load_texture("liquify-behind", image, TextureOptions::LINEAR);
        w.backdrop.made = Some((want, texture));
    }
    let strength = match w.backdrop.how {
        Behind::Behind => 1.0,
        Behind::InFront => w.backdrop.opacity / 100.0,
        Behind::Blend => w.backdrop.opacity / 200.0,
    };
    if let Some((_, t)) = &w.backdrop.made {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(t.id(), whole, uv, Color32::WHITE.gamma_multiply(strength));
    }
}
