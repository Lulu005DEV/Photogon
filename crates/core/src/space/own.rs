//! From colors as settings hold them to a picture's own values, and back.
//!
//! Text, shapes, fills, gradients, styles and brushes hold 8-bit red, green
//! and blue, whatever the mode of the picture. In CMYK and Lab pictures those
//! are sRGB, turned into the picture's own values where they are laid down. A
//! color that was picked as inks or as Lab is remembered next to its red,
//! green and blue (`Typed`), and laid down exactly as picked.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::lab;
use crate::cms::{GrayCurve, Press};
use crate::color::{Rgba8, from_f32, to_f32};
use crate::depth::Px;
use crate::geom::IRect;
use crate::rows::map;
use crate::tile::{InkPx, Make, Pixels, Sheet};

/// Own values of colors picked in a picture's own mode, by the red, green and
/// blue that stand for them: cyan, magenta, yellow and black as light, or
/// lightness, a, b and nothing.
pub type Typed = BTreeMap<[u8; 3], [u16; 4]>;

/// What the numbers of a picture mean.
#[derive(Clone, Default)]
pub enum Kind {
    /// Red, green and blue, also for gray and indexed pictures.
    #[default]
    Rgb,
    /// Linear light: 32-bit pictures.
    Linear,
    Lab,
    Inks(Arc<Press>),
}

/// The way between settings' colors and one picture's own values.
#[derive(Clone, Default)]
pub struct Own {
    pub kind: Kind,
    pub typed: Arc<Typed>,
    /// Which part of the inks a tool that knows four numbers is given.
    pub sheet: Sheet,
    /// What the numbers of a grayscale picture mean in light.
    pub gray: Option<Arc<GrayCurve>>,
    /// 8 bits a channel: tables go from whole numbers to whole numbers.
    pub eight: bool,
}

const FULL: f32 = 65535.0;

impl Own {
    /// Settings' colors are the picture's own values already.
    pub fn is_plain(&self) -> bool {
        matches!(self.kind, Kind::Rgb)
    }

    /// Amounts of light: a 32-bit picture.
    pub fn is_light(&self) -> bool {
        matches!(self.kind, Kind::Linear)
    }

    /// Whether colors can be mixed as red, green and blue.
    pub fn mixes_rgb(&self) -> bool {
        matches!(self.kind, Kind::Rgb | Kind::Linear)
    }

    fn typed(&self, p: Px) -> Option<[f32; 4]> {
        if self.typed.is_empty() {
            return None;
        }
        let [r, g, b, _] = from_f32(p);
        let exact = to_f32([r, g, b, 0]);
        let same = (0..3).all(|i| (exact[i] - p[i]).abs() < 1e-4);
        let found = same.then(|| self.typed.get(&[r, g, b])).flatten()?;
        Some(found.map(|v| f32::from(v) / FULL))
    }

    /// Settings' colors as inks, coverage kept.
    pub fn inks(&self, px: &[Px]) -> Vec<InkPx> {
        let Kind::Inks(press) = &self.kind else {
            return map(px, |p| [p[0], p[1], p[2], p[3], 1.0]);
        };
        let mut out = if flat(px) {
            let one = press.inks(&px[..1]);
            map(px, |p| [one[0][0], one[0][1], one[0][2], p[3], one[0][4]])
        } else {
            press.inks(px)
        };
        if !self.typed.is_empty() {
            for (o, p) in out.iter_mut().zip(px) {
                if let Some([c, m, y, k]) = self.typed(*p) {
                    *o = [c, m, y, p[3], k];
                }
            }
        }
        out
    }

    /// Settings' colors as the picture's own values: three of them and the
    /// coverage. In a CMYK picture these are the ones of the sheet in view.
    pub fn colors(&self, px: Vec<Px>) -> Vec<Px> {
        match &self.kind {
            Kind::Rgb => px,
            Kind::Linear => map(&px, |p| crate::transfer::decode_pixel(*p)),
            Kind::Lab => map(&px, |p| match self.typed(*p) {
                Some([l, a, b, _]) => [l, a, b, p[3]],
                None => lab::from_srgb(*p),
            }),
            Kind::Inks(_) => map(&self.inks(&px), |p| self.sheet.view(*p)),
        }
    }

    /// One 8-bit color as the picture's own values.
    pub fn color(&self, c: Rgba8) -> Px {
        self.colors(vec![to_f32(c)])[0]
    }

    /// The same with all numbers a pixel of the picture has.
    pub fn whole(&self, c: Rgba8) -> InkPx {
        match &self.kind {
            Kind::Inks(_) => self.ink(c),
            _ => {
                let [a, b, d, alpha] = self.color(c);
                [a, b, d, alpha, 1.0]
            }
        }
    }

    pub fn ink(&self, c: Rgba8) -> InkPx {
        self.inks(&[to_f32(c)])[0]
    }

    /// The picture's own values as settings' colors, which is also how they
    /// look on an sRGB screen.
    pub fn shown(&self, px: Vec<Px>) -> Vec<Px> {
        match &self.kind {
            Kind::Rgb => px,
            Kind::Linear => map(&px, |p| crate::transfer::encode_pixel(*p)),
            Kind::Lab => map(&px, |p| lab::to_srgb(*p)),
            // Without its black a pixel says little; see `shown_inks`.
            Kind::Inks(_) => {
                let five = map(&px, |p| [p[0], p[1], p[2], p[3], 1.0]);
                self.shown_inks(&five)
            }
        }
    }

    /// How a part of a layer looks.
    pub fn look(&self, pixels: &Pixels, rect: IRect) -> Vec<Px> {
        match pixels.store().make {
            Make::Inks => self.shown_inks(&pixels.read_inks(rect)),
            _ => self.shown(pixels.read_rect(rect)),
        }
    }

    pub fn shown_inks(&self, px: &[InkPx]) -> Vec<Px> {
        match &self.kind {
            Kind::Inks(press) => press.shown(px),
            _ => self.shown(map(px, |p| Sheet::Colors.view(*p))),
        }
    }
}

/// All of one color, as text, shapes and solid fills are.
fn flat(px: &[Px]) -> bool {
    let same = |a: &Px, b: &Px| a[..3] == b[..3];
    px.first().is_some_and(|f| px.iter().all(|p| same(p, f)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::cms::{Profile, Way, press_for};

    fn own(typed: Typed) -> Own {
        let press = press_for(&Profile::press_cmyk().unwrap(), Way::default()).unwrap();
        Own {
            kind: Kind::Inks(press),
            typed: Arc::new(typed),
            sheet: Sheet::Colors,
            gray: None,
            eight: false,
        }
    }

    #[test]
    fn a_picked_ink_color_is_laid_down_as_picked() {
        let black_only = [65535, 65535, 65535, 0];
        let own = own(Typed::from([([35, 31, 32], black_only)]));
        let laid = own.ink([35, 31, 32, 128]);
        assert_eq!([laid[0], laid[1], laid[2], laid[4]], [1.0, 1.0, 1.0, 0.0]);
        let other = own.ink([35, 31, 33, 255]);
        assert!(other[0] < 0.9, "another color goes through the profile");
        let on_black = Own {
            sheet: Sheet::Black,
            ..own
        };
        assert_eq!(on_black.color([35, 31, 32, 255]), [0.0, 0.0, 0.0, 1.0]);
    }
}
