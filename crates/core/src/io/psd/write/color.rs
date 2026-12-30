//! Colors as the records of a PSD keep them.

use std::cell::RefCell;

use super::desc::{Desc, Val};
use crate::space::{Kind, Own, lab};

thread_local! {
    /// What colors are written as; red, green and blue without it.
    static OWN: RefCell<Option<Own>> = const { RefCell::new(None) };
}

/// Writes in `work` the colors of settings as `own` has them: as inks in a
/// CMYK file, and as Lab in a Lab one.
pub fn colors_of<R>(own: Own, work: impl FnOnce() -> R) -> R {
    let outer = OWN.replace(Some(own));
    let done = work();
    OWN.replace(outer);
    done
}

/// A color of the settings.
pub fn color(c: [u8; 4]) -> Val {
    let own = OWN.with_borrow(|own| {
        let own = own.as_ref()?;
        match own.kind {
            Kind::Inks(_) => {
                let [c, m, y, _, k] = own.ink(c);
                let part = |v: f32| Val::Num((1.0 - f64::from(v)) * 100.0);
                let d = Desc::new("CMYC")
                    .with("Cyn ", part(c))
                    .with("Mgnt", part(m));
                Some(d.with("Ylw ", part(y)).with("Blck", part(k)))
            }
            Kind::Lab => {
                let [l, a, b] = lab::numbers(own.color(c)).map(|v| Val::Num(f64::from(v)));
                let d = Desc::new("LbCl").with("Lmnc", l);
                Some(d.with("A   ", a).with("B   ", b))
            }
            _ => None,
        }
    });
    own.map_or_else(|| rgb(c), Val::Obj)
}

/// A color as most records keep it.
pub fn rgb(c: [u8; 4]) -> Val {
    let part = |v: u8| Val::Num(f64::from(v));
    let d = Desc::new("RGBC").with("Rd  ", part(c[0]));
    Val::Obj(d.with("Grn ", part(c[1])).with("Bl  ", part(c[2])))
}
