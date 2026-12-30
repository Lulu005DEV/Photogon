//! Lens Blur: the blur of a lens with blades, by the same amount everywhere
//! or by how far away things are, which a mask or a channel tells.

use serde::{Deserialize, Serialize};

use super::Sheet;
use super::aperture::{Glow, Opening, blur};
use super::noise::{Grain, Noise, add};
use crate::filter::Image;
use crate::geom::IRect;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LensBlur {
    pub radius: f32,
    /// The sides of the opening: 3 to 8.
    pub blades: u32,
    /// How round they are, 0 to 1, and how far turned, in degrees.
    pub curve: f32,
    pub angle: f32,
    /// How much light brighter than `threshold` (0 to 255) glows, 0 to 1.
    pub light: f32,
    pub threshold: f32,
    pub noise: f32,
    pub gaussian: bool,
    pub one_color: bool,
    /// How far away things are, over the whole canvas.
    pub depth: Option<Sheet>,
    /// The number in it that is sharp, 0 to 255.
    pub focus: f32,
    pub invert: bool,
}

impl Default for LensBlur {
    fn default() -> Self {
        Self {
            radius: 15.0,
            blades: 6,
            curve: 0.0,
            angle: 0.0,
            light: 0.0,
            threshold: 255.0,
            noise: 0.0,
            gaussian: false,
            one_color: false,
            depth: None,
            focus: 0.0,
            invert: false,
        }
    }
}

impl LensBlur {
    /// The number of the depth map at a place of the canvas, 0 to 255.
    pub fn depth_at(&self, p: (f32, f32), canvas: IRect) -> Option<f32> {
        let map = self.depth.as_ref().filter(|m| m.is_sound())?;
        let x = p.0 / canvas.w.max(1) as f32 * map.width as f32;
        let y = p.1 / canvas.h.max(1) as f32 * map.height as f32;
        let v = map.between(x, y, 0) * 255.0;
        Some(if self.invert { 255.0 - v } else { v })
    }

    fn radius_at(&self, p: (f32, f32), canvas: IRect) -> f32 {
        match self.depth_at(p, canvas) {
            Some(v) => self.radius * (v - self.focus).abs() / 255.0,
            None => self.radius,
        }
    }

    pub fn scaled(&self, by: f32) -> Self {
        Self {
            radius: self.radius * by,
            ..self.clone()
        }
    }

    pub(super) fn run(&self, image: &Image, canvas: IRect) -> Vec<[f32; 4]> {
        let opening = Opening::bladed(self.blades, self.curve, self.angle.to_radians());
        let glow = if self.light > 0.0 {
            Glow {
                light: self.light,
                color: 0.0,
                range: ((self.threshold / 255.0).min(0.996), 1.0),
            }
        } else {
            Glow::NONE
        };
        let (ox, oy) = (image.rect.x as f32, image.rect.y as f32);
        let radius =
            |x: usize, y: usize| self.radius_at((ox + x as f32 + 0.5, oy + y as f32 + 0.5), canvas);
        let mut out = Image {
            rect: image.rect,
            width: image.width,
            height: image.height,
            open: image.open,
            data: blur(image, &opening, &glow, radius),
        };
        if self.noise > 0.0 {
            let noise = Noise {
                on: true,
                kind: if self.gaussian {
                    Grain::Gaussian
                } else {
                    Grain::Uniform
                },
                amount: self.noise,
                color: if self.one_color { 0.0 } else { 1.0 },
                highlights: 1.0,
                ..Noise::default()
            };
            let all = vec![1.0; out.data.len()];
            add(&mut out, &noise, &all);
        }
        out.data
    }
}
