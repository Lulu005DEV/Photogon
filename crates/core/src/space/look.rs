//! Work that judges colors the way eyes do, or that knows only red, green and
//! blue: it gets a picture in sRGB, and what it changed is turned back into
//! the picture's own values. Pixels it left alone keep theirs exactly.

use super::Own;
use crate::cms::{Intent, Transform};
use crate::composite::render_look;
use crate::depth::{Depth, Px};
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::mode::ColorMode;
use crate::rows::map;
use crate::tile::{Pixels, Sheet};

/// `px` in a picture's own values, for `sheet` if it is CMYK.
fn owned(own: &Own, px: Vec<Px>) -> Vec<Px> {
    own.colors(px)
}

impl Document {
    /// Whether the numbers of its pixels are red, green and blue (or gray).
    pub fn is_rgb(&self) -> bool {
        self.own().is_plain() && self.info.mode != ColorMode::Multichannel
    }

    /// A document that holds nothing and says no more than what the numbers of
    /// this one mean.
    pub fn meaning(&self) -> Self {
        let mut out = Self::empty(1, 1);
        out.info = self.info.clone();
        out.info.sheet = None;
        out.depth = self.depth;
        out
    }

    /// Whether pixels mean the same in both.
    pub fn speaks_like(&self, other: &Self) -> bool {
        match (&self.info.mode, &other.info.mode) {
            (ColorMode::Cmyk, ColorMode::Cmyk) => self.info.icc == other.info.icc,
            (ColorMode::Lab, ColorMode::Lab) => true,
            _ => {
                let light = self.is_light();
                light == other.is_light() && (light || self.is_rgb() && other.is_rgb())
            }
        }
    }

    /// Pixels of one of `other`'s layers, `rect` in the layer's own space, as
    /// this document's values: the four numbers its tools work on now.
    pub fn read_from(&self, other: &Self, pixels: &Pixels, rect: IRect) -> Vec<Px> {
        if self.speaks_like(other) {
            return pixels.read_on(self.info.sheet, rect);
        }
        owned(&self.own(), other.pixels_shown(pixels, rect))
    }

    /// `other` drawn, as this document's values.
    pub fn render_from(&self, other: &Self, rect: IRect) -> Vec<Px> {
        if !self.speaks_like(other) {
            return owned(&self.own(), render_look(other, rect));
        }
        if self.info.mode == ColorMode::Cmyk {
            let sheet = self.info.sheet.unwrap_or(Sheet::Colors);
            return map(&crate::composite::render_inks(other, rect), |p| {
                sheet.view(*p)
            });
        }
        crate::composite::render(other, rect)
    }

    /// Pixels with values of `of`, stored as this document stores its own.
    pub fn carried(&self, of: &Self, pixels: Pixels) -> Pixels {
        if self.speaks_like(of) {
            let pixels = pixels.convert(self.depth);
            return self.in_own_profile(of, &pixels).unwrap_or(pixels);
        }
        let own = of.own();
        let mut look = Pixels::new(of.depth);
        for coord in pixels.coords() {
            let rect = coord.rect();
            look.write_rect(rect, &own.look(&pixels, rect));
        }
        self.adopt(look)
    }

    /// RGB pixels of `of`, turned into this document's profile. `None` where
    /// there is nothing to turn.
    fn in_own_profile(&self, of: &Self, pixels: &Pixels) -> Option<Pixels> {
        let (from, to) = (of.profile(), self.profile());
        let same = from.same(&to);
        if same || !self.is_rgb() {
            return None;
        }
        let turn = Transform::rgb(&from, &to, Intent::RelativeColorimetric).ok()?;
        let mut out = Pixels::new(pixels.store());
        for coord in pixels.coords() {
            let rect = coord.rect();
            let mut block = pixels.read_rect(rect);
            turn.apply(&mut block);
            out.write_rect(rect, &block);
        }
        Some(out)
    }

    /// Another picture, drawn over `area` and stored as this document stores
    /// its own pixels. Its profile is taken into account.
    pub fn drawn_from(&self, picture: &Self, area: IRect) -> Pixels {
        let mut changed = None;
        if !self.speaks_like(picture) || picture.info.icc != self.info.icc {
            changed = picture.in_colors_of(self);
        }
        let picture = changed.as_ref().unwrap_or(picture);
        if self.speaks_like(picture) {
            let mut out = Pixels::new(self.store());
            out.write_inks(area, &crate::composite::render_whole(picture, area));
            return out;
        }
        let look = Pixels::from_rect(Depth::Float, area, &render_look(picture, area));
        self.adopt(look)
    }

    /// A copy whose look can be read as this document's RGB, or as sRGB if
    /// this one is not RGB.
    fn in_colors_of(&self, to: &Self) -> Option<Self> {
        let mut copy = if self.is_rgb() || self.is_light() {
            self.clone()
        } else {
            self.drawn_rgb()
        };
        let target = to.profile();
        if copy.profile().bytes() != target.bytes() {
            copy.convert_profile(&target, Intent::RelativeColorimetric)
                .ok()?;
        }
        Some(copy)
    }

    /// Writes pixels that look like `new` where they differ from `old`, which
    /// is how the layer looks now. `rect` is in canvas space.
    pub fn write_look(&mut self, id: LayerId, rect: IRect, old: &[Px], new: &[Px]) {
        let (own, store) = (self.own(), self.store());
        let Some(layer) = self.layers.get_mut(&id) else {
            return;
        };
        let (dx, dy) = layer.props.offset;
        let rect = rect.translate(-dx, -dy);
        if own.is_plain() {
            return layer.pixels.write_rect(rect, new);
        }
        let changed: Vec<usize> = (0..new.len()).filter(|&i| old[i] != new[i]).collect();
        let picked: Vec<Px> = changed.iter().map(|&i| new[i]).collect();
        if store.make == crate::tile::Make::Inks {
            let mut all = layer.pixels.read_inks(rect);
            for (i, p) in changed.into_iter().zip(own.inks(&picked)) {
                all[i] = p;
            }
            layer.pixels.write_inks(rect, &all);
        } else {
            let mut all = layer.pixels.read_rect(rect);
            for (i, p) in changed.into_iter().zip(own.colors(picked)) {
                all[i] = p;
            }
            layer.pixels.write_rect(rect, &all);
        }
    }
}
