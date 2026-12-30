//! The checkerboard behind pictures.

use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};

use crate::settings::view::{CheckerSize, ViewPrefs};

/// The checkerboard that shows through transparent pixels.
pub struct Checker {
    pub texture: TextureHandle,
    /// The side of one square, in points.
    pub square: f32,
    made_for: (CheckerSize, [[u8; 3]; 2]),
}

impl Checker {
    pub fn new(ctx: &Context, prefs: &ViewPrefs) -> Self {
        let made_for = (prefs.checker_size, prefs.checker_colors);
        let [a, b] = prefs
            .checker_colors
            .map(|[r, g, b]| Color32::from_rgb(r, g, b));
        // No squares at all: the first colour everywhere.
        let b = if prefs.checker_size == CheckerSize::None {
            a
        } else {
            b
        };
        let image = ColorImage::new([2, 2], vec![a, b, b, a]);
        Self {
            texture: ctx.load_texture("checkerboard", image, TextureOptions::NEAREST_REPEAT),
            square: prefs.checker_size.points(),
            made_for,
        }
    }

    /// Redraws it if Preferences changed it.
    pub fn refresh(&mut self, ctx: &Context, prefs: &ViewPrefs) {
        if self.made_for != (prefs.checker_size, prefs.checker_colors) {
            *self = Self::new(ctx, prefs);
        }
    }
}
