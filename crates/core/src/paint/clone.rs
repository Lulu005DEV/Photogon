//! Where the clone stamp and healing brush take their pixels from.

use crate::depth::Px;
use crate::doc::{Document, LayerId};
use crate::fill::{Pattern, PatternFill, PatternRef};
use crate::geom::IRect;
use crate::tile::Pixels;

use super::clone_warp::{Warp, sample};

#[derive(Clone, Debug)]
enum Origin {
    /// One layer's pixels as they were, with the layer's position.
    /// The document says what the numbers mean; it holds nothing else.
    Layer(Pixels, (i32, i32), Box<Document>),
    /// The whole picture as it was, rendered only where it is needed.
    Image(Box<Document>),
    /// A pattern tile laid from the canvas corner (the offset shifts it).
    Pattern(Pattern, f32),
}

/// A frozen picture to copy from, `offset` pixels away from the brush.
#[derive(Clone, Debug)]
pub struct CloneSource {
    from: Origin,
    pub offset: (i32, i32),
    warp: Option<Warp>,
}

impl CloneSource {
    pub fn layer(doc: &Document, id: LayerId, offset: (i32, i32)) -> Option<Self> {
        let layer = doc.layer(id)?;
        Some(Self {
            from: Origin::Layer(
                layer.pixels.clone(),
                layer.props.offset,
                Box::new(doc.meaning()),
            ),
            offset,
            warp: None,
        })
    }

    /// Pixels made for the purpose, already in canvas space.
    pub(super) fn pixels(doc: &Document, pixels: Pixels) -> Self {
        Self {
            from: Origin::Layer(pixels, (0, 0), Box::new(doc.meaning())),
            offset: (0, 0),
            warp: None,
        }
    }

    /// A pattern, `scale` percent of its size, starting `phase` pixels from
    /// the canvas corner.
    pub fn pattern(tile: Pattern, scale: f32, phase: (i32, i32)) -> Self {
        Self {
            from: Origin::Pattern(tile, scale),
            offset: (-phase.0, -phase.1),
            warp: None,
        }
    }

    pub fn image(doc: &Document, offset: (i32, i32)) -> Self {
        Self {
            from: Origin::Image(Box::new(doc.clone())),
            offset,
            warp: None,
        }
    }

    /// The copy scaled, turned or mirrored; a plain warp changes nothing.
    pub fn warped(mut self, warp: Warp) -> Self {
        self.warp = (!warp.is_plain()).then_some(warp);
        self
    }

    /// The pixels that belong under canvas `rect`, as values of `to`.
    pub fn read(&self, to: &Document, rect: IRect) -> Vec<Px> {
        match self.warp {
            Some(warp) => self.read_warped(to, rect, warp),
            None => self.raw(to, rect.translate(self.offset.0, self.offset.1)),
        }
    }

    /// The same as it looks, in sRGB.
    pub fn look(&self, rect: IRect) -> Vec<Px> {
        self.read(&Document::empty(1, 1), rect)
    }

    /// The copy resampled: each pixel looks up where it comes from.
    fn read_warped(&self, to: &Document, rect: IRect, warp: Warp) -> Vec<Px> {
        let base = (
            warp.anchor.0 + self.offset.0 as f32,
            warp.anchor.1 + self.offset.1 as f32,
        );
        let from = |x: f32, y: f32| {
            let v = warp.source_vector((x, y));
            (base.0 + v.0, base.1 + v.1)
        };
        let (right, bottom) = ((rect.x + rect.w) as f32, (rect.y + rect.h) as f32);
        let corners = [
            from(rect.x as f32, rect.y as f32),
            from(right, rect.y as f32),
            from(rect.x as f32, bottom),
            from(right, bottom),
        ];
        let low = |f: fn(&(f32, f32)) -> f32| corners.iter().map(f).fold(f32::MAX, f32::min);
        let high = |f: fn(&(f32, f32)) -> f32| corners.iter().map(f).fold(f32::MIN, f32::max);
        let (x0, y0) = (
            low(|c| c.0).floor() as i32 - 2,
            low(|c| c.1).floor() as i32 - 2,
        );
        let (x1, y1) = (
            high(|c| c.0).ceil() as i32 + 2,
            high(|c| c.1).ceil() as i32 + 2,
        );
        let have = IRect::new(x0, y0, x1 - x0, y1 - y0);
        let pixels = self.raw(to, have);
        let mut out = Vec::with_capacity(rect.area());
        for y in rect.y..rect.y + rect.h {
            for x in rect.x..rect.x + rect.w {
                let (sx, sy) = from(x as f32 + 0.5, y as f32 + 0.5);
                out.push(sample(have, &pixels, sx, sy));
            }
        }
        out
    }

    /// The picture's own pixels at canvas-space `wanted`.
    fn raw(&self, to: &Document, wanted: IRect) -> Vec<Px> {
        match &self.from {
            Origin::Layer(plane, (x, y), of) => to.read_from(of, plane, wanted.translate(-x, -y)),
            Origin::Image(doc) => to.render_from(doc, wanted),
            Origin::Pattern(tile, scale) => {
                let fill = PatternFill {
                    pattern: PatternRef::Doc(tile.id),
                    scale: *scale,
                    phase: (0, 0),
                    ..PatternFill::default()
                };
                let px = fill.render(std::slice::from_ref(tile), wanted, IRect::new(0, 0, 1, 1));
                to.own().colors(px)
            }
        }
    }
}
