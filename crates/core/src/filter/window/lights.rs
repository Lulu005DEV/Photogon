//! Lighting Effects: any number of lights over the picture, which can have a
//! bumpy surface. Places and sizes are in pixels of the canvas.

use serde::{Deserialize, Serialize};

use super::Sheet;
use crate::filter::Image;
use crate::filter::fx::util::{luma, map};
use crate::geom::IRect;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LightKind {
    /// A cone from the lamp to the place it is aimed at.
    #[default]
    Spot,
    /// To all sides.
    Point,
    /// From far away: only its direction counts.
    Infinite,
}

impl LightKind {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Spot, "Spot"),
        (Self::Point, "Point"),
        (Self::Infinite, "Infinite"),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Light {
    pub kind: LightKind,
    pub on: bool,
    pub color: [f32; 3],
    /// Below zero it takes light away. -1 to 1.
    pub intensity: f32,
    /// Where the lamp is, how high above the picture, and what it is aimed at.
    pub at: (f32, f32),
    pub height: f32,
    pub aim: (f32, f32),
    /// Half the width of a spot, in pixels where it is aimed at.
    pub size: f32,
    /// How much of it is fully lit, 0 to 1.
    pub hotspot: f32,
}

/// What gives the surface its bumps.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Texture {
    #[default]
    None,
    Red,
    Green,
    Blue,
    /// The brightness of the picture.
    Gray,
    /// A channel or a mask, over the whole canvas.
    Map(Sheet),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lights {
    pub lights: Vec<Light>,
    /// The color and strength of the light that is everywhere.
    pub ambient_color: [f32; 3],
    pub ambience: f32,
    /// In stops.
    pub exposure: f32,
    pub gloss: f32,
    /// Whether what shines has the light's color (0) or the picture's (1).
    pub metallic: f32,
    pub texture: Texture,
    /// How high the bumps are, 0 to 1.
    pub height: f32,
}

impl Default for Lights {
    fn default() -> Self {
        Self {
            lights: Vec::new(),
            ambient_color: [1.0; 3],
            ambience: 0.15,
            exposure: 0.0,
            gloss: 0.0,
            metallic: 0.0,
            texture: Texture::None,
            height: 0.25,
        }
    }
}

type V3 = [f32; 3];

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: V3) -> V3 {
    let n = dot(a, a).sqrt().max(1e-6);
    a.map(|c| c / n)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A light ready for use.
struct Lamp {
    kind: LightKind,
    color: V3,
    at: V3,
    /// From the lamp to its aim.
    way: V3,
    /// Cosines of the cone: nothing beyond the first, all within the second.
    cone: (f32, f32),
    /// Where it is half as strong.
    range: f32,
}

impl Lamp {
    fn new(l: &Light) -> Self {
        let at = [l.at.0, l.at.1, l.height.max(1.0)];
        let to = [l.aim.0 - l.at.0, l.aim.1 - l.at.1, -at[2]];
        let far = dot(to, to).sqrt().max(1.0);
        let edge = (l.size.max(1.0) / far).atan();
        let inner = edge * l.hotspot.clamp(0.0, 0.98);
        let lit = 2.0 * l.intensity;
        Self {
            kind: l.kind,
            color: l.color.map(|c| c * lit),
            at,
            way: unit(to),
            cone: (edge.cos(), inner.cos().max(edge.cos() + 1e-4)),
            range: match l.kind {
                LightKind::Point => l.size.max(1.0).hypot(at[2]),
                _ => far * 2.0,
            },
        }
    }

    /// The way to the lamp from a place, and how much of it arrives.
    fn seen(&self, p: V3) -> (V3, f32) {
        if self.kind == LightKind::Infinite {
            return (self.way.map(|c| -c), 1.0);
        }
        let d = [self.at[0] - p[0], self.at[1] - p[1], self.at[2] - p[2]];
        let to = unit(d);
        let near = 1.0 / (1.0 + dot(d, d) / (self.range * self.range));
        let cone = if self.kind == LightKind::Spot {
            smooth(self.cone.0, self.cone.1, -dot(to, self.way))
        } else {
            1.0
        };
        (to, near * cone)
    }
}

impl Lights {
    pub fn scaled(&self, by: f32) -> Self {
        let mut out = self.clone();
        for l in &mut out.lights {
            l.at = (l.at.0 * by, l.at.1 * by);
            l.aim = (l.aim.0 * by, l.aim.1 * by);
            (l.height, l.size) = (l.height * by, l.size * by);
        }
        out
    }

    /// The height of the surface at a pixel.
    fn bump(&self, image: &Image, x: isize, y: isize, canvas: IRect) -> f32 {
        let one = |k: usize| {
            let p = image.at(x, y);
            if p[3] > 1e-6 { p[k] / p[3] } else { 0.0 }
        };
        match &self.texture {
            Texture::None => 0.0,
            Texture::Red => one(0),
            Texture::Green => one(1),
            Texture::Blue => one(2),
            Texture::Gray => luma(image.at(x, y)),
            Texture::Map(map) if map.is_sound() => {
                let px = (image.rect.x + x as i32) as f32 + 0.5;
                let py = (image.rect.y + y as i32) as f32 + 0.5;
                map.between(
                    px / canvas.w.max(1) as f32 * map.width as f32,
                    py / canvas.h.max(1) as f32 * map.height as f32,
                    0,
                )
            }
            Texture::Map(_) => 0.0,
        }
    }

    pub(super) fn run(&self, image: &Image, canvas: IRect) -> Vec<[f32; 4]> {
        let lamps: Vec<Lamp> = self.lights.iter().filter(|l| l.on).map(Lamp::new).collect();
        let steep = self.height * 8.0;
        let flat = self.texture == Texture::None || steep <= 0.0;
        let gain = 2f32.powf(self.exposure);
        let hard = 8.0 + self.gloss.clamp(0.0, 1.0) * 80.0;
        map(image, |x, y| {
            let p = image.at(x, y);
            let normal = if flat {
                [0.0, 0.0, 1.0]
            } else {
                let b = |dx, dy| self.bump(image, x + dx, y + dy, canvas);
                unit([
                    (b(-1, 0) - b(1, 0)) * 0.5 * steep,
                    (b(0, -1) - b(0, 1)) * 0.5 * steep,
                    1.0,
                ])
            };
            let here = [
                (image.rect.x + x as i32) as f32 + 0.5,
                (image.rect.y + y as i32) as f32 + 0.5,
                0.0,
            ];
            let mut lit = self.ambient_color.map(|c| c * self.ambience);
            let mut shine = [0.0f32; 3];
            for lamp in &lamps {
                let (to, much) = lamp.seen(here);
                let falls = dot(normal, to).max(0.0) * much;
                let half = unit([to[0], to[1], to[2] + 1.0]);
                let glint = dot(normal, half).max(0.0).powf(hard) * self.gloss * much;
                for k in 0..3 {
                    lit[k] += lamp.color[k] * falls;
                    shine[k] += lamp.color[k] * glint;
                }
            }
            let c = |k: usize| {
                let own = if p[3] > 1e-6 { p[k] / p[3] } else { 0.0 };
                let glint = shine[k] * (1.0 + (own - 1.0) * self.metallic);
                ((own * lit[k] + glint) * gain).max(0.0) * p[3]
            };
            [c(0), c(1), c(2), p[3]]
        })
    }
}
