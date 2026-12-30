//! Which space a document's pixels are in, and work that sees one sheet of a
//! CMYK picture at a time.

use std::sync::Arc;

use super::{Cmyk, Kind, Own, Space};
use crate::blend::{BlendMode, over, over_filled_by};
use crate::cms::{Profile, Space as Class, Way, gray_curve, press_for, working};
use crate::depth::{Depth, Px};
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::tile::{InkPx, Make, Pixels, Plane, Sheet, Store};

/// How a pixel goes over another in some mode, both in a picture's own values.
pub type Lay = fn(Px, Px, BlendMode) -> Px;

fn lab_over(dst: Px, src: Px, mode: BlendMode) -> Px {
    over_filled_by(dst, src, mode, 1.0, |m, b: [f32; 3], s| {
        super::lab::blend(m, b, s)
    })
}

fn light_over(dst: Px, src: Px, mode: BlendMode) -> Px {
    super::Linear::over(dst, src, mode, 1.0)
}

/// The same for pixels with all their numbers, and with the fill opacity that
/// is part of the upper one's coverage: eight modes treat that in their own way.
pub type LayWhole = fn(InkPx, InkPx, BlendMode, f32) -> InkPx;

impl Document {
    /// Whether its numbers are amounts of light, which only 32-bit pictures
    /// have. Those saved before 0.3.4 hold numbers as the others do until
    /// `become_light`.
    pub fn is_light(&self) -> bool {
        self.info.linear && self.depth == Depth::Float
    }

    /// How a whole pixel goes over another, whatever the mode.
    pub fn lay_whole(&self) -> LayWhole {
        fn four<S: Space<Px = Px>>(d: InkPx, s: InkPx, mode: BlendMode, fill: f32) -> InkPx {
            let see = |p| Sheet::Colors.view(p);
            let [a, b, c, alpha] = S::over(see(d), see(s), mode, fill);
            [a, b, c, alpha, 1.0]
        }
        match self.info.mode {
            ColorMode::Cmyk => Cmyk::over,
            ColorMode::Lab => four::<super::Lab>,
            _ if self.is_light() => four::<super::Linear>,
            _ => four::<super::Rgb>,
        }
    }

    /// How its tools lay one pixel over another. Of a CMYK picture they see a
    /// sheet at a time; black thrice is a gray, which gives the modes that know
    /// hues the black of the right one of the two.
    pub fn lay(&self) -> Lay {
        match self.info.mode {
            ColorMode::Lab => lab_over,
            _ if self.is_light() => light_over,
            _ => over,
        }
    }

    /// How this document's layers are stored.
    pub fn store(&self) -> Store {
        let make = match self.info.mode {
            ColorMode::Cmyk if self.info.sheet.is_none() => Make::Inks,
            ColorMode::Multichannel => Make::Sheet,
            _ => Make::Colors,
        };
        Store {
            depth: self.depth,
            make,
        }
    }

    /// The same, also while only one sheet is in view.
    pub fn store_whole(&self) -> Store {
        let make = match self.info.mode {
            ColorMode::Cmyk => Make::Inks,
            _ => self.store().make,
        };
        Store {
            depth: self.depth,
            make,
        }
    }

    /// The CMYK profile the picture's inks are for: its own, or the working
    /// one when it has none.
    pub fn press_profile(&self) -> Option<Profile> {
        let own = self.info.icc.as_ref().and_then(|b| Profile::parse(b).ok());
        own.filter(|p| p.space() == Class::Cmyk)
            .or_else(|| working().cmyk.clone())
    }

    /// Takes note of colors picked as inks (or as Lab, in a Lab picture), so
    /// that they are laid down exactly. What it knows already stays.
    pub fn learn(&mut self, picked: &super::Typed) {
        let new = |k: &[u8; 3]| !self.info.typed.contains_key(k);
        if picked.keys().any(new) {
            let mut all = (*self.info.typed).clone();
            for (k, v) in picked {
                all.entry(*k).or_insert(*v);
            }
            self.info.typed = Arc::new(all);
        }
    }

    /// The way between the colors of settings and this document's own values.
    pub fn own(&self) -> Own {
        let kind = match self.info.mode {
            ColorMode::Cmyk => self
                .press_profile()
                .and_then(|p| press_for(&p, Way::default()))
                .map_or(Kind::Rgb, Kind::Inks),
            ColorMode::Lab => Kind::Lab,
            _ if self.is_light() => Kind::Linear,
            _ => Kind::Rgb,
        };
        Own {
            kind,
            typed: Arc::clone(&self.info.typed),
            sheet: self.info.sheet.unwrap_or_default(),
            eight: self.depth == Depth::Eight,
            gray: self
                .info
                .mode
                .is_single_channel()
                .then(|| gray_curve(self.info.icc.as_ref())),
        }
    }

    /// Pixels in settings' colors (a render of text or a shape, a picture from
    /// elsewhere), stored as this document stores its own.
    pub fn adopt(&self, pixels: Pixels) -> Pixels {
        let (own, store) = (self.own(), self.store());
        if own.is_plain() && pixels.store().make == store.make {
            return pixels.convert(store.depth);
        }
        let mut out = Pixels::new(store);
        for coord in pixels.coords() {
            let rect = coord.rect();
            let block = pixels.read_rect(rect);
            match store.make {
                Make::Inks => out.write_inks(rect, &own.inks(&block)),
                _ => out.write_rect(rect, &own.colors(block)),
            }
        }
        out
    }

    /// Gives a text or shape layer the pixels it was drawn as.
    pub fn set_drawn(&mut self, id: LayerId, plane: Plane<[u8; 4]>) {
        let pixels = self.adopt(Pixels::U8(plane));
        if let Some(layer) = self.layers.get_mut(&id) {
            layer.pixels = pixels;
        }
    }

    /// A part of a layer's pixels, in canvas space, as they look: in sRGB, or
    /// in the document's own RGB.
    pub fn layer_shown(&self, layer: &crate::doc::Layer, rect: IRect) -> Vec<Px> {
        let (dx, dy) = layer.props.offset;
        self.pixels_shown(&layer.pixels, rect.translate(-dx, -dy))
    }

    pub fn pixels_shown(&self, pixels: &Pixels, rect: IRect) -> Vec<Px> {
        self.own().look(pixels, rect)
    }

    /// Looks at one sheet of a CMYK picture, or at the picture again.
    pub(crate) fn look_at(&mut self, sheet: Option<Sheet>) {
        self.info.sheet = sheet;
        for layer in self.layers.values_mut() {
            layer.pixels.look_at(sheet.unwrap_or_default());
        }
    }

    /// Does `work`, which knows only four numbers per pixel. In a CMYK picture
    /// it is done twice from the same start: once with cyan, magenta and
    /// yellow, and once with black for all three. Then the two outcomes are
    /// put together. Returns what it said about the colors.
    pub fn on_sheets<R>(&mut self, mut work: impl FnMut(&mut Self) -> R) -> R {
        if self.info.mode != ColorMode::Cmyk || self.info.sheet.is_some() {
            return work(self);
        }
        let mut black = self.clone();
        self.look_at(Some(Sheet::Colors));
        black.look_at(Some(Sheet::Black));
        let said = work(self);
        work(&mut black);
        self.join(&black);
        said
    }

    fn join(&mut self, black: &Self) {
        self.look_at(None);
        let store = self.store();
        for layer in self.layers.values_mut() {
            let Some(other) = black.layers.get(&layer.id) else {
                continue;
            };
            layer.pixels = joined(&layer.pixels, &other.pixels, store);
        }
    }
}

/// The colors of one outcome with the black of the other. Either may have
/// come back as plain four-number pixels.
fn joined(colors: &Pixels, black: &Pixels, store: Store) -> Pixels {
    let whole = |p: &Pixels| p.store().make == Make::Inks;
    if whole(colors) && whole(black) {
        let mut out = colors.clone();
        out.join_black(black);
        return out;
    }
    let mut out = Pixels::new(store);
    let mut coords = colors.coords();
    coords.sort_unstable();
    for coord in coords {
        let rect = coord.rect();
        let (c, k) = (colors.read_rect(rect), black.read_rect(rect));
        let block: Vec<_> = c
            .iter()
            .zip(&k)
            .map(|(c, k)| [c[0], c[1], c[2], c[3], k[0]])
            .collect();
        out.write_inks(rect, &block);
    }
    out
}
