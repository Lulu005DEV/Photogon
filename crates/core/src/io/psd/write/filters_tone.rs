//! Adjustments of the Image menu as smart filters.

use super::desc::{Desc, Val};
use super::filters::{Record, letters};
use crate::adjust::{Adjustment, LevelsChannel};

/// The channels by name: the whole picture, then its colors. Only the CMYK
/// ones have a black.
pub(in crate::io::psd) const RGB: [&str; 5] = ["Cmps", "Rd  ", "Grn ", "Bl  ", "Blck"];
pub(in crate::io::psd) const CMYK: [&str; 5] = ["Cmps", "Cyn ", "Mgnt", "Yllw", "Blck"];

fn channel(class: &str, name: &'static str) -> Desc {
    Desc::new(class).with("Chnl", Val::List(vec![Val::Channel(name)]))
}

/// The settings that count, each with the name of its channel. A setting for
/// black is only there in CMYK pictures.
fn named<T>(all: &[T; 5], idle: impl Fn(&T) -> bool) -> Vec<(&'static str, &T)> {
    let names = if idle(&all[4]) { RGB } else { CMYK };
    let used = if idle(&all[4]) { 4 } else { 5 };
    names.into_iter().zip(all).take(used).collect()
}

pub(super) fn adjustment(a: &Adjustment) -> Option<Record> {
    let custom = |d: Desc| {
        d.with(
            "presetKind",
            Val::pick("presetKindType", "presetKindCustom"),
        )
    };
    Some(match a {
        Adjustment::Curves(all) => {
            let straight = |c: &[(u8, u8)]| c == [(0, 0), (255, 255)];
            let own = named(all, |c| straight(c)).into_iter().enumerate();
            let own = own.filter(|(i, (_, c))| *i == 0 || !straight(c));
            let own = own.map(|(_, (name, c))| {
                let point = |p: &(u8, u8)| Val::point("Pnt ", f64::from(p.0), f64::from(p.1));
                channel("CrvA", name).with("Crv ", Val::List(c.iter().map(point).collect()))
            });
            let d = custom(Desc::named("Crvs", "Curves"));
            (
                "Curves",
                letters(b"Crvs"),
                Some(d.with("Adjs", Val::list(own))),
            )
        }
        Adjustment::Levels(all) => {
            let own = named(all, |l| *l == LevelsChannel::default()).into_iter();
            let own = own.map(|(name, l)| {
                let two = |a: u8, b: u8| Val::List([a, b].map(|v| Val::Int(i32::from(v))).to_vec());
                channel("LvlA", name)
                    .with("Inpt", two(l.black, l.white))
                    .with("Gmm ", Val::Num(f64::from(l.gamma)))
                    .with("Otpt", two(l.out_black, l.out_white))
            });
            let d = custom(Desc::named("Lvls", "Levels"));
            (
                "Levels",
                letters(b"Lvls"),
                Some(d.with("Adjs", Val::list(own))),
            )
        }
        Adjustment::BrightnessContrast {
            brightness,
            contrast,
            legacy,
        } => {
            let d = Desc::named("BrgC", "Brightness/Contrast")
                .with("Brgh", Val::Int(*brightness))
                .with("Cntr", Val::Int(*contrast))
                .with("useLegacy", Val::Bool(*legacy));
            ("Brightness/Contrast", letters(b"BrgC"), Some(d))
        }
        Adjustment::Invert => ("Invert", letters(b"Invr"), None),
        _ => return None,
    })
}
