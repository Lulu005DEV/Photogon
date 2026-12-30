//! Art History Brush: repaints an earlier state of the layer as a spray of
//! brush marks, each in the colour the source has at that spot. The styles
//! say how long the marks are, how much they stray and how they curl; how
//! they look in detail is Photogon's own.

use serde::{Deserialize, Serialize};

use super::rng::Rng;
use super::{
    BrushImages, BrushSettings, CloneSource, Pen, Stroke, StrokeKit, StrokeMode, can_paint,
};
use crate::color::from_f32;
use crate::doc::{Document, LayerId};
use crate::geom::IRect;

/// The shape of the marks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArtKind {
    #[default]
    TightShort,
    TightMedium,
    TightLong,
    LooseMedium,
    LooseLong,
    Dab,
    TightCurl,
    TightCurlLong,
    LooseCurl,
    LooseCurlLong,
}

impl ArtKind {
    pub const ALL: [(Self, &'static str); 10] = [
        (Self::TightShort, "Tight Short"),
        (Self::TightMedium, "Tight Medium"),
        (Self::TightLong, "Tight Long"),
        (Self::LooseMedium, "Loose Medium"),
        (Self::LooseLong, "Loose Long"),
        (Self::Dab, "Dab"),
        (Self::TightCurl, "Tight Curl"),
        (Self::TightCurlLong, "Tight Curl Long"),
        (Self::LooseCurl, "Loose Curl"),
        (Self::LooseCurlLong, "Loose Curl Long"),
    ];

    /// The length of a mark in pixels at an ordinary size, how far it strays
    /// from its way in radians, and how far it turns along its length.
    fn shape(self) -> (f32, f32, f32) {
        match self {
            Self::TightShort => (12.0, 0.4, 0.0),
            Self::TightMedium => (24.0, 0.4, 0.0),
            Self::TightLong => (48.0, 0.4, 0.0),
            Self::LooseMedium => (24.0, 1.6, 0.5),
            Self::LooseLong => (48.0, 1.6, 0.5),
            Self::Dab => (0.0, 0.0, 0.0),
            Self::TightCurl => (30.0, 0.5, 5.0),
            Self::TightCurlLong => (60.0, 0.5, 8.0),
            Self::LooseCurl => (30.0, 1.8, 3.5),
            Self::LooseCurlLong => (60.0, 1.8, 6.0),
        }
    }
}

/// How the marks look and where they land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArtStyle {
    pub kind: ArtKind,
    /// How wide around the pointer they land, in pixels.
    pub area: f32,
    /// Places that differ from the source by no more than this stay as they
    /// are, 0 to 1.
    pub tolerance: f32,
}

pub struct ArtStroke {
    layer: LayerId,
    mark: BrushSettings,
    images: BrushImages,
    source: CloneSource,
    style: ArtStyle,
    rng: Rng,
    last: (f32, f32),
    pen: Pen,
    leftover: f32,
    /// Everything changed so far, in canvas space.
    pub touched: IRect,
}

impl ArtStroke {
    /// `brush` is what each mark is painted with; `source` is the state being
    /// repainted.
    pub fn begin(
        doc: &mut Document,
        layer: LayerId,
        brush: BrushSettings,
        kit: StrokeKit,
        (source, style): (CloneSource, ArtStyle),
        at: (f32, f32),
    ) -> Option<Self> {
        if !can_paint(doc, layer) {
            return None;
        }
        let mut stroke = Self {
            layer,
            mark: BrushSettings {
                smoothing: 0.0,
                build_up: false,
                ..brush
            },
            images: kit.images,
            source,
            style,
            rng: Rng::new(brush.seed),
            last: at,
            pen: kit.pen.unwrap_or(Pen::pressed(kit.pressure)),
            leftover: 0.0,
            touched: IRect::EMPTY,
        };
        stroke.spray(doc, at, 0.0);
        Some(stroke)
    }

    /// Moves to `to`, spraying marks along the way.
    pub fn line_to(&mut self, doc: &mut Document, to: (f32, f32), pen: Pen) {
        self.pen = pen;
        let (dx, dy) = (to.0 - self.last.0, to.1 - self.last.1);
        let length = dx.hypot(dy);
        let step = (self.style.area * 0.2).max(3.0);
        let heading = dy.atan2(dx);
        let mut along = step - self.leftover;
        while along <= length {
            let t = along / length;
            self.spray(doc, (self.last.0 + dx * t, self.last.1 + dy * t), heading);
            along += step;
        }
        self.leftover = (length - (along - step)).max(0.0);
        self.last = to;
    }

    fn spray(&mut self, doc: &mut Document, at: (f32, f32), heading: f32) {
        // Enough of them to cover the area, however thin they are.
        let area = (self.style.area * 0.5).max(1.0);
        let (long, ..) = self.style.kind.shape();
        let covers = self.mark.size * (self.mark.size + long);
        let count = (area * area / covers.max(1.0) * 0.8).clamp(2.0, 30.0) as u32;
        for _ in 0..count {
            let (angle, reach) = (self.rng.unit() * std::f32::consts::TAU, self.rng.unit());
            let from = (
                at.0 + angle.cos() * reach.sqrt() * area,
                at.1 + angle.sin() * reach.sqrt() * area,
            );
            self.one(doc, from, heading);
        }
    }

    /// One mark that starts at `from`.
    fn one(&mut self, doc: &mut Document, from: (f32, f32), heading: f32) {
        // Always the same numbers, so that a skipped mark moves no other.
        let (stray, size, side) = (self.rng.signed(), self.rng.unit(), self.rng.signed());
        let spot = IRect::new(from.0.floor() as i32, from.1.floor() as i32, 1, 1);
        let Some(&seen) = self.source.look(spot).first() else {
            return;
        };
        if seen[3] <= 0.0 || !doc.canvas().contains(spot.x, spot.y) {
            return;
        }
        let now = doc
            .layer(self.layer)
            .and_then(|l| doc.layer_shown(l, spot).first().copied());
        let differs = now.is_none_or(|n| {
            let far = (0..3).map(|k| (n[k] - seen[k]).abs()).fold(0.0, f32::max);
            n[3] <= 0.0 || far > self.style.tolerance
        });
        if self.style.tolerance > 0.0 && !differs {
            return;
        }
        let (long, wild, curl) = self.style.kind.shape();
        let long = long * (0.6 + 0.8 * size);
        let mut way = heading + stray * wild;
        let turn = curl * side.signum() * (0.5 + 0.5 * side.abs());
        let mode = StrokeMode::Paint(from_f32(seen));
        let kit = StrokeKit {
            images: self.images.clone(),
            pen: Some(self.pen),
            ..StrokeKit::default()
        };
        let Some(mut mark) = Stroke::begin_with(doc, self.layer, mode, self.mark, kit, from) else {
            return;
        };
        let parts = if curl > 0.0 { 12 } else { 1 };
        let mut to = from;
        if long > 0.0 {
            for _ in 0..parts {
                let step = long / parts as f32;
                to = (to.0 + way.cos() * step, to.1 + way.sin() * step);
                way += turn / parts as f32;
                mark.line_to(doc, to);
            }
        }
        mark.finish(doc);
        self.touched = self.touched.union(mark.touched);
    }
}
