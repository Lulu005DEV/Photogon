//! Turning the numbers of a picture from those of one mode into another's:
//! RGB, CMYK and Lab. Between two that are not sRGB the way leads through a
//! wide RGB, so that inks and strong Lab colors are not clipped to sRGB.

use std::sync::Arc;

use rayon::prelude::*;

use super::{ColorMode, ModeError};
use crate::cms::{Intent, Middle, Press, Profile, Transform, Way, press_for, wide, working};
use crate::color::to_f32;
use crate::depth::Px;
use crate::doc::Document;
use crate::space::{Kind, Own, Typed, lab};
use crate::tile::{InkPx, Pixels, Sheet, Store};

/// Four numbers with the fifth that only CMYK has.
pub(super) fn whole(px: Vec<Px>) -> Vec<InkPx> {
    px.into_iter()
        .map(|p| [p[0], p[1], p[2], p[3], 1.0])
        .collect()
}

fn four(px: &[InkPx]) -> Vec<Px> {
    px.iter().map(|p| Sheet::Colors.view(*p)).collect()
}

fn wide_press(press: &Press, way: Way) -> Result<Arc<Press>, ModeError> {
    let way = Way {
        middle: Middle::Wide,
        ..way
    };
    press_for(&press.profile, way).ok_or(ModeError::NoPress)
}

/// `colors` of settings that were picked in the old mode, for the new one.
fn typed(old: &Own, turn: impl Fn(&[InkPx]) -> Vec<InkPx>) -> Typed {
    let unit = |v: u16| f32::from(v) / 65535.0;
    let word = |v: f32| (v.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16;
    old.typed
        .iter()
        .map(|(rgb, v)| {
            let [a, b, c, d] = v.map(unit);
            let [a, b, c, _, d] = turn(&[[a, b, c, 1.0, d]])[0];
            (*rgb, [a, b, c, d].map(word))
        })
        .collect()
}

impl Document {
    /// Stores all pixels anew: `f` gets those of one tile with all their
    /// numbers and gives them in the new mode. The originals of smart objects
    /// go with them.
    pub(super) fn turn_pixels(&mut self, store: Store, f: impl Fn(&[InkPx]) -> Vec<InkPx> + Sync) {
        let turned = |old: &Pixels| {
            let made: Vec<_> = old
                .coords()
                .into_par_iter()
                .map(|c| (c.rect(), f(&old.read_inks(c.rect()))))
                .collect();
            let mut new = Pixels::new(store);
            for (rect, block) in made {
                new.write_inks(rect, &block);
            }
            new
        };
        for layer in self.layers.values_mut() {
            layer.pixels = turned(&layer.pixels);
            if let crate::doc::LayerKind::Smart(spec) = &mut layer.props.kind {
                spec.filter_mask.forget();
            }
        }
        for source in &mut self.extras.sources {
            source.pixels = turned(&source.pixels);
        }
    }

    /// Settings hold sRGB colors in pictures that are not RGB.
    fn settings_to_srgb(&mut self) -> Result<(), ModeError> {
        let from = self.profile();
        if self.info.icc.is_some() && !from.is_srgb() {
            let to = Transform::rgb(&from, &Profile::srgb(), Intent::RelativeColorimetric)?;
            self.recolor_settings(|c| crate::doc::recolor_8bit(c, |b| to.apply(b)));
        }
        Ok(())
    }

    /// Makes an RGB or Lab picture CMYK, with the inks of the working press.
    pub(super) fn become_cmyk(&mut self, way: Way) -> Result<(), ModeError> {
        let profile = working()
            .cmyk
            .clone()
            .map_or_else(Profile::press_cmyk, Ok)?;
        self.become_inks_of(&profile, way)
    }

    /// The same for the inks of `profile`.
    pub(crate) fn become_inks_of(&mut self, profile: &Profile, way: Way) -> Result<(), ModeError> {
        let press = press_for(profile, way).ok_or(ModeError::NoPress)?;
        let (old, from) = (self.own(), self.profile());
        let mut store = self.store();
        store.make = crate::tile::Make::Inks;
        if let Kind::Inks(before) = &old.kind {
            let (from, to) = (wide_press(before, way)?, wide_press(&press, way)?);
            let turn = |px: &[InkPx]| to.inks(&from.shown(px));
            self.turn_pixels(store, turn);
            self.info.typed = Arc::new(typed(&old, turn));
        } else if self.info.mode == ColorMode::Lab {
            let strong = wide_press(&press, way)?;
            let turn = |px: &[InkPx]| strong.inks(&wide::from_lab(&four(px)));
            self.turn_pixels(store, turn);
            self.info.typed = Arc::new(typed(&old, turn));
        } else if self.info.icc.is_some() && !from.is_srgb() {
            let strong = wide_press(&press, way)?;
            self.turn_pixels(store, |px| {
                let mut px = four(px);
                // The same transform was built for the profile before.
                let _ = wide::from_rgb(&mut px, &from, way.intent);
                strong.inks(&px)
            });
            self.settings_to_srgb()?;
        } else {
            self.turn_pixels(store, |px| press.inks(&four(px)));
        }
        self.info.mode = ColorMode::Cmyk;
        self.info.icc = Some(Arc::clone(profile.bytes()));
        Ok(())
    }

    pub(super) fn become_lab(&mut self) -> Result<(), ModeError> {
        let (old, from) = (self.own(), self.profile());
        let mut store = self.store();
        store.make = crate::tile::Make::Colors;
        if let Kind::Inks(press) = &old.kind {
            let strong = wide_press(press, Way::default())?;
            let turn = |px: &[InkPx]| whole(wide::to_lab(&strong.shown(px)));
            self.turn_pixels(store, turn);
            self.info.typed = Arc::new(typed(&old, turn));
        } else if self.info.icc.is_some() && !from.is_srgb() {
            self.turn_pixels(store, |px| {
                let mut px = four(px);
                let _ = wide::from_rgb(&mut px, &from, Intent::RelativeColorimetric);
                whole(wide::to_lab(&px))
            });
            self.settings_to_srgb()?;
        } else {
            self.turn_pixels(store, |px| {
                whole(
                    px.iter()
                        .map(|p| lab::from_srgb(Sheet::Colors.view(*p)))
                        .collect(),
                )
            });
        }
        self.info.mode = ColorMode::Lab;
        self.info.icc = None;
        Ok(())
    }

    fn become_wide_rgb(&mut self, own: &Own, store: Store, to: &Profile) -> Result<(), ModeError> {
        let way = Way::default();
        let last = Transform::rgb(&Profile::pro_photo(), to, way.intent)?;
        let strong = match &own.kind {
            Kind::Inks(press) => Some(wide_press(press, way)?),
            _ => None,
        };
        self.turn_pixels(store, |px| {
            let mut px = match &strong {
                Some(press) => press.shown(px),
                None => wide::from_lab(&four(px)),
            };
            last.apply(&mut px);
            whole(px)
        });
        let small = Transform::rgb(&Profile::srgb(), to, way.intent)?;
        self.recolor_settings(|c| crate::doc::recolor_8bit(c, |b| small.apply(b)));
        Ok(())
    }

    /// Makes a CMYK or Lab picture one in the RGB working space. Others are
    /// left alone.
    pub(super) fn become_rgb(&mut self) {
        self.become_rgb_of(&working().rgb);
    }

    /// The same for any RGB profile.
    pub(crate) fn become_rgb_of(&mut self, target: &Profile) {
        let own = self.own();
        if !matches!(self.info.mode, ColorMode::Cmyk | ColorMode::Lab) {
            return;
        }
        let mut store = self.store();
        store.make = crate::tile::Make::Colors;
        if !target.is_srgb() && self.become_wide_rgb(&own, store, target).is_ok() {
            self.info.mode = ColorMode::Rgb;
            self.info.icc = Some(Arc::clone(target.bytes()));
            self.info.typed = Arc::default();
            return;
        }
        self.turn_pixels(store, |px| whole(own.shown_inks(px)));
        self.info.mode = ColorMode::Rgb;
        self.info.icc = None;
        self.info.typed = Arc::default();
    }
}

/// The color an ink alone prints as, on white.
pub(super) fn ink_color(press: &Press, i: usize) -> [u8; 4] {
    let mut inks = [0.0; 4];
    inks[i] = 1.0;
    let [r, g, b] = press.printed(inks);
    crate::color::from_f32([r, g, b, to_f32([255; 4])[3]])
}
