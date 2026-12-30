//! Filters that have more settings than a row of numbers can hold, and a
//! window of their own to set them: Blur Gallery, Lens Blur, Lighting Effects
//! and Displace.

mod aperture;
mod blur_pins;
mod blurs;
mod displace;
mod lens;
mod lights;
mod noise;
mod opening;
mod sheet;
mod sweep;
mod turn;

pub use blurs::{Blurs, Bokeh, Field, Iris, Spot, Tilt, Used};
pub use displace::Displace;
pub use lens::LensBlur;
pub use lights::{Light, LightKind, Lights, Texture};
pub use noise::{Grain, Noise};
pub use sheet::Sheet;
pub use sweep::{Strobe, Track, curve};
pub use turn::Spin;

use serde::{Deserialize, Serialize};

use super::Image;
use super::apply::{Plan, apply_planned};
use crate::doc::{Document, LayerId};
use crate::geom::IRect;

/// One of them. The names are in project files and never change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Large {
    BlurGallery(Blurs),
    LensBlur(LensBlur),
    Lighting(Lights),
    Displace(Displace),
}

impl Large {
    pub fn name(&self) -> &'static str {
        match self {
            Self::BlurGallery(_) => "Blur Gallery",
            Self::LensBlur(_) => "Lens Blur",
            Self::Lighting(_) => "Lighting Effects",
            Self::Displace(_) => "Displace",
        }
    }

    /// Whether it leaves every picture as it is.
    pub fn is_nothing(&self) -> bool {
        match self {
            Self::BlurGallery(b) => b.is_nothing(),
            Self::LensBlur(l) => l.radius < 0.3 && l.noise <= 0.0,
            Self::Lighting(_) => false,
            Self::Displace(d) => d.across == 0.0 && d.down == 0.0 || !d.map.is_sound(),
        }
    }

    fn reach(&self) -> i32 {
        match self {
            Self::BlurGallery(b) => {
                let paths = b.paths.iter().map(|p| p.speed.0.max(p.speed.1));
                let path = paths.fold(0.0, f32::max);
                let spin = b.spins.iter().map(|s| s.radius.0.max(s.radius.1));
                (b.most() + path).max(spin.fold(0.0, f32::max)).ceil() as i32 + 2
            }
            Self::LensBlur(l) => l.radius.ceil() as i32 + 2,
            Self::Lighting(_) => 1,
            // Wrapping round reads from anywhere.
            Self::Displace(d) if d.wrap => 100_000,
            Self::Displace(d) => d.reach(),
        }
    }

    fn spreads(&self) -> bool {
        !matches!(self, Self::Lighting(_))
    }

    /// Of an image on this canvas; `frame` is the selection's box, or the
    /// canvas.
    pub fn run(&self, image: &Image, canvas: IRect, frame: IRect) -> Vec<[f32; 4]> {
        match self {
            Self::BlurGallery(b) => b.run(image, canvas),
            Self::LensBlur(l) => l.run(image, canvas),
            Self::Lighting(l) => l.run(image, canvas),
            Self::Displace(d) => d.run(image, frame),
        }
    }

    /// The same for a copy of the picture `by` times as large.
    pub fn scaled(&self, by: f32) -> Self {
        match self {
            Self::BlurGallery(b) => Self::BlurGallery(b.scaled(by)),
            Self::LensBlur(l) => Self::LensBlur(l.scaled(by)),
            Self::Lighting(l) => Self::Lighting(l.scaled(by)),
            Self::Displace(d) => Self::Displace(Displace {
                across: d.across * by,
                down: d.down * by,
                ..d.clone()
            }),
        }
    }
}

/// Does it to the pixels of a layer, inside the selection.
pub fn apply(doc: &mut Document, id: LayerId, work: &Large) -> bool {
    if work.is_nothing() {
        return false;
    }
    let plan = Plan {
        reach: work.reach(),
        fills: false,
        spreads: work.spreads(),
        only: None,
    };
    doc.on_sheets(|doc| {
        apply_planned(doc, id, plan, |image, canvas, frame| {
            work.run(image, canvas, frame)
        })
    })
}
