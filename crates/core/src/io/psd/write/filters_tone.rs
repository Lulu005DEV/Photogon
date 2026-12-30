//! Adjustments of the Image menu as smart filters.

use super::desc::{Desc, Val};
use super::filters::{Record, letters};
use crate::adjust::Adjustment;

const CHANNELS: [&str; 4] = ["Cmps", "Rd  ", "Grn ", "Bl  "];

fn channel(class: &str, i: usize) -> Desc {
    Desc::new(class).with("Chnl", Val::List(vec![Val::Channel(CHANNELS[i])]))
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
            let own = all.iter().enumerate();
            let own = own.filter(|(i, c)| *i == 0 || !straight(c)).map(|(i, c)| {
                let point = |p: &(u8, u8)| Val::point("Pnt ", f64::from(p.0), f64::from(p.1));
                channel("CrvA", i).with("Crv ", Val::List(c.iter().map(point).collect()))
            });
            let d = custom(Desc::named("Crvs", "Curves"));
            (
                "Curves",
                letters(b"Crvs"),
                Some(d.with("Adjs", Val::list(own))),
            )
        }
        Adjustment::Levels(all) => {
            let own = all.iter().enumerate().map(|(i, l)| {
                let two = |a: u8, b: u8| Val::List([a, b].map(|v| Val::Int(i32::from(v))).to_vec());
                channel("LvlA", i)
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
