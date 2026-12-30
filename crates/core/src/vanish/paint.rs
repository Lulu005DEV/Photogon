//! Painting and cloning along the planes.

use super::lay::{inside, laid, light, places, sampled, shown};
use rayon::prelude::*;

use super::sheet::Sheet;
use crate::depth::Px;
use crate::geom::IRect;
use crate::tile::{Pixels, Plane};

/// How what is laid down takes up its surroundings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Heal {
    #[default]
    Off,
    /// Their light only.
    Luminance,
    /// Their light and color.
    On,
}

/// The brush: sizes on the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tip {
    pub radius: f64,
    /// 0 to 1.
    pub hardness: f64,
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    Color([f32; 3]),
    /// Copies from this far away on the sheet.
    Copy(f64, f64),
}

/// An area of the sheet that limits what is done, with a soft edge.
pub type Within = Option<([f64; 4], f64)>;

/// One stroke of the brush or the stamp.
pub struct Work {
    /// The layer before the stroke, and the picture that is copied.
    before: Pixels,
    from: Pixels,
    cover: Plane<u8>,
    touched: Option<IRect>,
    how: How,
    tip: Tip,
    heal: Heal,
    within: Within,
    canvas: IRect,
}

impl Work {
    /// `layer` and `from` are in canvas pixels.
    pub fn new(layer: &Pixels, from: &Pixels, canvas: IRect, how: How, tip: Tip) -> Self {
        Self {
            before: layer.clone(),
            from: from.clone(),
            cover: Plane::new(0),
            touched: None,
            how,
            tip,
            heal: Heal::Off,
            within: None,
            canvas,
        }
    }

    pub fn healing(mut self, heal: Heal) -> Self {
        self.heal = heal;
        self
    }

    pub fn within(mut self, within: Within) -> Self {
        self.within = within;
        self
    }

    /// What the stroke puts at each pixel of `rect`, whether it covers it or
    /// not.
    fn stuff(
        &self,
        sheet: &Sheet,
        rect: IRect,
        places: &[Option<(f64, f64)>],
        old: &[Px],
    ) -> Vec<Px> {
        match self.how {
            How::Copy(du, dv) => {
                let from = |p: &Option<(f64, f64)>| p.and_then(|(u, v)| sheet.out(u + du, v + dv));
                sampled(&self.from, &places.iter().map(from).collect::<Vec<_>>())
            }
            How::Color(c) => {
                debug_assert_eq!(rect.area(), old.len());
                let one = |p: &Px| {
                    let c = match self.heal {
                        Heal::Off => c,
                        // The color with the light and shade that is there.
                        _ => c.map(|v| (v + light([p[0], p[1], p[2]]) - light(c)).clamp(0.0, 1.0)),
                    };
                    [c[0], c[1], c[2], 1.0]
                };
                old.iter().map(one).collect()
            }
        }
    }

    /// Goes on to `to`, both on the sheet.
    pub fn stroke(&mut self, layer: &mut Pixels, sheet: &Sheet, from: (f64, f64), to: (f64, f64)) {
        let r = self.tip.radius;
        let area = [
            from.0.min(to.0) - r,
            from.1.min(to.1) - r,
            from.0.max(to.0) + r,
            from.1.max(to.1) + r,
        ];
        let rect = shown(sheet, area, self.canvas);
        if rect.is_empty() {
            return;
        }
        let places = places(sheet, rect);
        let hard = self.tip.hardness.clamp(0.0, 0.98);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let long = (dx * dx + dy * dy).max(1e-12);
        let mut cover = self.cover.read_rect(rect);
        cover.par_iter_mut().zip(&places).for_each(|(c, p)| {
            let Some((u, v)) = *p else {
                return;
            };
            let t = (((u - from.0) * dx + (v - from.1) * dy) / long).clamp(0.0, 1.0);
            let d = (u - from.0 - dx * t).hypot(v - from.1 - dy * t) / r;
            let x = ((1.0 - d) / (1.0 - hard)).clamp(0.0, 1.0);
            let much = x * x * (3.0 - 2.0 * x) * inside(self.within, u, v);
            *c = (*c).max((much * 255.0 + 0.5) as u8);
        });
        self.cover.write_rect(rect, &cover);
        self.touched = Some(self.touched.map_or(rect, |t| t.union(rect)));
        let old = self.before.read_rect(rect);
        let new = self.stuff(sheet, rect, &places, &old);
        let w = rect.w as usize;
        layer.write_rect(
            rect,
            &laid(&old, &new, &cover, w, Heal::Off, self.tip.opacity),
        );
    }

    /// The stroke is over: what was copied is healed.
    pub fn end(self, layer: &mut Pixels, sheet: &Sheet) {
        let Some(rect) = self.touched else {
            return;
        };
        if self.heal == Heal::Off || matches!(self.how, How::Color(_)) {
            return;
        }
        let rect = rect.inflate(1).intersect(self.canvas);
        let places = places(sheet, rect);
        let old = self.before.read_rect(rect);
        let new = self.stuff(sheet, rect, &places, &old);
        let cover = self.cover.read_rect(rect);
        let w = rect.w as usize;
        layer.write_rect(
            rect,
            &laid(&old, &new, &cover, w, self.heal, self.tip.opacity),
        );
    }
}
