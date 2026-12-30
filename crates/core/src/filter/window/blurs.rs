//! Blur Gallery: five ways to say where a picture is blurred, each with as
//! many pins as one likes, together in one step. Places and sizes are in
//! pixels of the canvas.

pub use super::blur_pins::{Field, Iris, Spot, Tilt};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::aperture::{Glow, Opening, blur};
use super::noise::{Noise, add};
use super::sweep::{Strobe, Track, along};
use super::turn::{Spin, turned};
use crate::filter::Image;
use crate::geom::IRect;

/// Which of the five are switched on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Used {
    pub field: bool,
    pub iris: bool,
    pub tilt: bool,
    pub path: bool,
    pub spin: bool,
}

impl Default for Used {
    fn default() -> Self {
        Self {
            field: true,
            iris: true,
            tilt: true,
            path: true,
            spin: true,
        }
    }
}

/// Light Bokeh, Bokeh Color and the Light Range.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bokeh {
    pub light: f32,
    pub color: f32,
    /// From 0 to 255, as the sliders show it.
    pub range: (f32, f32),
}

impl Default for Bokeh {
    fn default() -> Self {
        Self {
            light: 0.0,
            color: 0.0,
            range: (191.0, 255.0),
        }
    }
}

impl Bokeh {
    fn glow(self) -> Glow {
        if self.light <= 0.0 && self.color <= 0.0 {
            return Glow::NONE;
        }
        Glow {
            light: self.light,
            color: self.color,
            range: (self.range.0 / 255.0, self.range.1 / 255.0),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Blurs {
    pub used: Used,
    pub fields: Vec<Field>,
    pub irises: Vec<Iris>,
    pub tilts: Vec<Tilt>,
    pub paths: Vec<Track>,
    pub spins: Vec<Spin>,
    pub bokeh: Bokeh,
    /// Of the path and of the spin blur.
    pub strobe: Strobe,
    pub noise: Noise,
}

impl Blurs {
    /// The radius of the blur at a place. What is sharp for one iris or band
    /// is sharp; the pins of Field Blur count beside them.
    pub fn radius(&self, p: Spot) -> f32 {
        let mut most = 0.0f32;
        if self.used.field && !self.fields.is_empty() {
            let (mut sum, mut weight) = (0.0, 0.0);
            for f in &self.fields {
                let d = (p.0 - f.at.0).powi(2) + (p.1 - f.at.1).powi(2);
                let w = 1.0 / (d + 1.0);
                sum += w * f.blur;
                weight += w;
            }
            most = sum / weight;
        }
        let irises = self.irises.iter().filter(|_| self.used.iris);
        let tilts = self.tilts.iter().filter(|_| self.used.tilt);
        let all = irises
            .map(|i| (i.blur, i.share(p)))
            .chain(tilts.map(|t| (t.blur, t.share(p))));
        let (mut blur, mut share, mut any) = (0.0f32, 1.0f32, false);
        for (own, part) in all {
            any = true;
            blur = blur.max(own);
            share *= part;
        }
        if any { most.max(blur * share) } else { most }
    }

    /// The largest radius there is.
    pub fn most(&self) -> f32 {
        let fields = self.fields.iter().filter(|_| self.used.field);
        let irises = self.irises.iter().filter(|_| self.used.iris);
        let tilts = self.tilts.iter().filter(|_| self.used.tilt);
        fields
            .map(|f| f.blur)
            .chain(irises.map(|i| i.blur))
            .chain(tilts.map(|t| t.blur))
            .fold(0.0, f32::max)
    }

    pub fn is_nothing(&self) -> bool {
        let paths = self.used.path && self.paths.iter().any(Track::moves);
        let spins = self.used.spin && self.spins.iter().any(|s| s.turn > 0.0);
        self.most() < 0.3 && !paths && !spins
    }

    /// The same for a copy of the picture `by` times as large.
    pub fn scaled(&self, by: f32) -> Self {
        let mut out = self.clone();
        let spot = |p: &mut Spot| *p = (p.0 * by, p.1 * by);
        for f in &mut out.fields {
            spot(&mut f.at);
            f.blur *= by;
        }
        for i in &mut out.irises {
            spot(&mut i.at);
            spot(&mut i.radius);
            i.blur *= by;
        }
        for t in &mut out.tilts {
            spot(&mut t.at);
            (t.band, t.full, t.blur) = (t.band * by, t.full * by, t.blur * by);
        }
        out.paths.iter_mut().for_each(|p| p.scale(by));
        for s in &mut out.spins {
            spot(&mut s.at);
            spot(&mut s.radius);
        }
        out.noise.size *= by;
        out
    }

    /// Everything, one after the other.
    pub(super) fn run(&self, image: &Image, _canvas: IRect) -> Vec<[f32; 4]> {
        let (ox, oy) = (image.rect.x as f32, image.rect.y as f32);
        let at = |x: usize, y: usize| (ox + x as f32 + 0.5, oy + y as f32 + 0.5);
        let mut now = Image {
            rect: image.rect,
            width: image.width,
            height: image.height,
            open: image.open,
            data: image.data.clone(),
        };
        // How far each pixel lost its grain.
        let mut lost = vec![0.0f32; now.data.len()];
        let mut note = |much: &(dyn Fn(usize, usize) -> f32 + Sync)| {
            lost.par_iter_mut().enumerate().for_each(|(i, l)| {
                let r = much(i % image.width, i / image.width);
                *l = l.max((r / 3.0).clamp(0.0, 1.0));
            });
        };
        if self.most() >= 0.3 {
            let radius = |x: usize, y: usize| self.radius(at(x, y));
            now.data = blur(&now, &Opening::round(), &self.bokeh.glow(), radius);
            note(&radius);
        }
        if self.used.path && self.paths.iter().any(Track::moves) {
            let (made, far) = along(&now, &self.paths, &self.strobe);
            now.data = made;
            note(&|x, y| far[y * image.width + x] / 2.0);
        }
        if self.used.spin && !self.spins.is_empty() {
            let (made, far) = turned(&now, &self.spins, &self.strobe);
            now.data = made;
            note(&|x, y| far[y * image.width + x] / 2.0);
        }
        if self.noise.on {
            add(&mut now, &self.noise, &lost);
        }
        now.data
    }
}
