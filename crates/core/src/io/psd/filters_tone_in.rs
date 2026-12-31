//! Adjustments among the smart filters of a PSD.

use ag_psd::descriptor::{Descriptor, DescriptorValue as V, ReferenceItem};

use super::filter_table::letters;
use super::filters_in::num;
use super::settings::{number, numbers, yes};
use super::write::filters_tone::{CMYK, RGB};
use crate::adjust::{Adjustment, LevelsChannel};

/// Which channel a curve or a set of levels is for.
fn channel(d: &Descriptor) -> Option<usize> {
    let Some(V::List(all)) = d.get("Chnl") else {
        return Some(0);
    };
    let Some(V::Reference(items)) = all.first() else {
        return Some(0);
    };
    let Some(ReferenceItem::Enumerated(name)) = items.first() else {
        return None;
    };
    let known = |names: [&str; 5]| names.iter().position(|n| name.ends_with(n));
    known(RGB).or_else(|| known(CMYK))
}

fn each(d: &Descriptor) -> impl Iterator<Item = &Descriptor> {
    let all = match d.get("Adjs") {
        Some(V::List(all)) => all.as_slice(),
        _ => &[],
    };
    all.iter().filter_map(|v| match v {
        V::Descriptor(d) => Some(d),
        _ => None,
    })
}

pub fn adjustment(id: i32, d: &Descriptor) -> Option<Adjustment> {
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    if id == letters(b"Invr") {
        return Some(Adjustment::Invert);
    }
    if id == letters(b"BrgC") {
        return Some(Adjustment::BrightnessContrast {
            brightness: num(d, "Brgh") as i32,
            contrast: num(d, "Cntr") as i32,
            legacy: yes(d, "useLegacy") == Some(true),
        });
    }
    if id == letters(b"Crvs") {
        let line = || vec![(0, 0), (255, 255)];
        let mut out = [line(), line(), line(), line(), line()];
        for one in each(d) {
            let Some(V::List(points)) = one.get("Crv ") else {
                return None; // drawn by hand
            };
            let own = points.iter().filter_map(|p| match p {
                V::Descriptor(p) => Some((byte(num(p, "Hrzn")), byte(num(p, "Vrtc")))),
                _ => None,
            });
            out[channel(one)?] = own.collect();
        }
        return Some(Adjustment::Curves(out));
    }
    if id == letters(b"Lvls") {
        let mut out = [LevelsChannel::default(); 5];
        for one in each(d) {
            let to = &mut out[channel(one)?];
            if let [black, white] = numbers(one, "Inpt")[..] {
                (to.black, to.white) = (byte(black), byte(white));
            }
            if let [black, white] = numbers(one, "Otpt")[..] {
                (to.out_black, to.out_white) = (byte(black), byte(white));
            }
            to.gamma = number(one, "Gmm ").map_or(1.0, |g| g as f32);
        }
        return Some(Adjustment::Levels(out));
    }
    None
}
