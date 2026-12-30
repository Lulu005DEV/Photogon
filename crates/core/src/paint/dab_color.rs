//! The color of a dab: Color Dynamics.

use super::dab::Dabber;
use crate::color::{Rgba8, hsl_to_rgb, rgb_to_hsl};

impl Dabber {
    /// `back` is how far the control has gone to the background color.
    pub(super) fn colour(&mut self, fg: Rgba8, bg: Rgba8, back: f32) -> [u8; 3] {
        let c = &self.brush.colour;
        let mut rgb = [0, 1, 2].map(|i| f32::from(fg[i]) / 255.0);
        let t = (back + self.rng.unit() * c.foreground_background).min(1.0);
        for (i, v) in rgb.iter_mut().enumerate() {
            *v += (f32::from(bg[i]) / 255.0 - *v) * t;
        }
        let (h, s, l) = rgb_to_hsl(rgb[0], rgb[1], rgb[2]);
        let h = h + c.hue * 0.5 * self.rng.signed();
        let s = (s + c.saturation * self.rng.signed()).clamp(0.0, 1.0);
        let l = (l + c.brightness * 0.5 * self.rng.signed()).clamp(0.0, 1.0);
        let s = if c.purity > 0.0 {
            s + (1.0 - s) * c.purity.min(1.0) * f32::from(u8::from(s > 0.0))
        } else {
            s * (1.0 + c.purity.max(-1.0))
        };
        let (r, g, b) = hsl_to_rgb(h, s, l);
        [r, g, b].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
    }
}
