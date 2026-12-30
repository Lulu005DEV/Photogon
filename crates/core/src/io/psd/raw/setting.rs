//! Colors in the settings of layers and channels. They become red, green and
//! blue; in a CMYK or Lab file the exact numbers are written down as well, so
//! that they are laid down as they were picked.

use std::cell::RefCell;

use super::color::from_lab;
use crate::cms::press;
use crate::color::from_f32;
use crate::space::{Kind, Own, Typed, lab};

thread_local! {
    /// What the numbers of the picture being read mean, and the exact colors
    /// met so far.
    static BOOK: RefCell<Option<(Own, Typed)>> = const { RefCell::new(None) };
}

/// Reads settings in `work` for a picture with values of `own`.
pub fn noting<R>(own: Own, work: impl FnOnce() -> R) -> R {
    // A smart object's file may be read in the middle of another.
    let outer = BOOK.replace(Some((own, Typed::new())));
    let done = work();
    BOOK.replace(outer);
    done
}

/// The exact colors met so far.
pub fn met() -> Typed {
    BOOK.with_borrow(|b| b.as_ref().map_or_else(Typed::new, |b| b.1.clone()))
}

fn word(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16
}

fn note(typed: &mut Typed, rgb: [f32; 3], own: [f32; 4]) {
    let [r, g, b, _] = from_f32([rgb[0], rgb[1], rgb[2], 1.0]);
    typed.entry([r, g, b]).or_insert(own.map(word));
}

/// How these amounts of ink look, as sRGB.
pub fn printed(inks: [f32; 4]) -> [f32; 3] {
    let own = BOOK.with_borrow_mut(|book| {
        let (own, typed) = book.as_mut()?;
        let Kind::Inks(press) = &own.kind else {
            return None;
        };
        let rgb = press.printed(inks);
        note(typed, rgb, inks.map(|v| 1.0 - v));
        Some(rgb)
    });
    own.unwrap_or_else(|| match press() {
        Some(press) => press.printed(inks),
        None => [0, 1, 2].map(|i| (1.0 - inks[i]) * (1.0 - inks[3])),
    })
}

pub fn from_picked(numbers: [f32; 3]) -> [f32; 3] {
    let rgb = from_lab(numbers);
    BOOK.with_borrow_mut(|book| {
        if let Some((own, typed)) = book
            && matches!(own.kind, Kind::Lab)
        {
            let [l, a, b, _] = lab::stored(numbers, 1.0);
            note(typed, rgb, [l, a, b, 0.0]);
        }
    });
    rgb
}

/// What a colour in a layer's settings means here, for every kind of colour
/// Photoshop can store.
pub fn setting(c: &ag_psd::psd::Color) -> [f32; 3] {
    use ag_psd::psd::Color as C;
    match c {
        C::Rgb(c) => [c.r, c.g, c.b].map(|v| v as f32 / 255.0),
        C::Rgba(c) => [c.r, c.g, c.b].map(|v| v as f32 / 255.0),
        C::Frgb(c) => [c.fr, c.fg, c.fb].map(|v| v as f32),
        C::Hsb(c) => {
            let part = |v: f64| (v as f32 / 100.0).clamp(0.0, 1.0);
            from_hsb(c.h.rem_euclid(1.0) as f32, part(c.s), part(c.b))
        }
        C::Cmyk(c) => {
            let inks = [c.c, c.m, c.y, c.k].map(|v| (v as f32 / 100.0).clamp(0.0, 1.0));
            printed(inks)
        }
        C::Lab(c) => from_picked([c.l as f32, c.a as f32, c.b as f32]),
        // Percent of black ink.
        C::Grayscale(c) => [(1.0 - c.k as f32 / 100.0).clamp(0.0, 1.0); 3],
    }
}

/// A colour stored as four numbers and the number of its colour space, as the
/// resources do.
pub fn numbered(space: u16, v: [u16; 4]) -> [u8; 4] {
    let part = |v: u16| f32::from(v) / 65535.0;
    let [r, g, b] = match space {
        1 => from_hsb(part(v[0]), part(v[1]), part(v[2])),
        2 => {
            // Stored upside down: 0 is all the ink there can be.
            let inks = v.map(|v| 1.0 - part(v));
            printed(inks)
        }
        7 => {
            let ab = |v: u16| f32::from(v as i16) / 100.0;
            from_picked([f32::from(v[0]) / 100.0, ab(v[1]), ab(v[2])])
        }
        8 => [1.0 - f32::from(v[0]) / 10_000.0; 3],
        _ => [part(v[0]), part(v[1]), part(v[2])],
    };
    crate::color::from_f32([r, g, b, 1.0])
}

fn from_hsb(h: f32, s: f32, b: f32) -> [f32; 3] {
    let part = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        b - b * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [part(5.0), part(3.0), part(1.0)]
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::cms::{Profile, Way, press_for};
    use crate::color::to_f32;

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.012)
    }

    #[test]
    fn hue_saturation_brightness() {
        assert!(near(from_hsb(0.0, 1.0, 1.0), [1.0, 0.0, 0.0]));
        assert!(near(from_hsb(1.0 / 3.0, 1.0, 0.5), [0.0, 0.5, 0.0]));
        assert!(near(from_hsb(0.6, 0.0, 0.7), [0.7; 3]));
    }

    #[test]
    fn inks_of_a_cmyk_file_are_kept_exactly() {
        let press = press_for(&Profile::press_cmyk().unwrap(), Way::default()).unwrap();
        let own = Own {
            kind: Kind::Inks(press),
            ..Own::default()
        };
        // Black ink alone, stored upside down.
        let black = [65_535, 65_535, 65_535, 0];
        let (rgb, typed) = noting(own.clone(), || (numbered(2, black), met()));
        let own = Own {
            typed: std::sync::Arc::new(typed),
            ..own
        };
        let inks = own.inks(&[to_f32(rgb)])[0];
        assert_eq!(inks, [1.0, 1.0, 1.0, 1.0, 0.0]);
    }
}
