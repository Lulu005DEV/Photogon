//! Colors picked as inks or as Lab. Everywhere else a color is red, green and
//! blue; this remembers what those stood for, so that a CMYK or Lab picture
//! gets exactly what was asked for.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use photogon_core::cms::Press;
use photogon_core::color::{Rgba8, from_f32, to_f32};
use photogon_core::mode::ColorMode;
use photogon_core::space::{Typed, lab};
use photogon_core::{Document, Px};

#[derive(Default)]
struct Book {
    inks: Typed,
    lab: Typed,
}

/// Most colors remembered of each kind.
const MOST: usize = 4000;

fn book() -> MutexGuard<'static, Book> {
    static BOOK: OnceLock<Mutex<Book>> = OnceLock::new();
    let book = BOOK.get_or_init(Mutex::default);
    book.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn word(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0 + 0.5) as u16
}

/// Keeps `value` under `rgb`, or under a neighbour that no other value has:
/// two mixtures can look alike and still be two.
fn keep(all: &mut Typed, rgb: [u8; 3], value: [u16; 4]) -> [u8; 3] {
    if all.len() >= MOST {
        all.clear();
    }
    let steps = [0i16, -1, 1, -2, 2];
    for r in steps {
        for g in steps {
            for b in steps {
                let near = [(rgb[0], r), (rgb[1], g), (rgb[2], b)];
                let key = near.map(|(v, by)| (i16::from(v) + by).clamp(0, 255) as u8);
                if all.get(&key).is_none_or(|v| *v == value) {
                    all.insert(key, value);
                    return key;
                }
            }
        }
    }
    all.insert(rgb, value);
    rgb
}

/// Whether a color was given as inks, which can always be printed.
pub fn is_inks(c: Rgba8) -> bool {
    book().inks.contains_key(&[c[0], c[1], c[2]])
}

/// The color that stands for amounts of the four inks, each 0 to 1.
pub fn inks(press: &Press, amounts: [f32; 4]) -> Rgba8 {
    let [r, g, b] = press.printed(amounts);
    let light = amounts.map(|v| word(1.0 - v));
    let [r, g, b, _] = from_f32([r, g, b, 1.0]);
    let [r, g, b] = keep(&mut book().inks, [r, g, b], light);
    [r, g, b, 255]
}

/// The color that stands for a stored Lab pixel.
pub fn lab_color(stored: Px) -> Rgba8 {
    let value = [stored[0], stored[1], stored[2], 0.0].map(word);
    let [r, g, b, _] = from_f32(lab::to_srgb(stored));
    let [r, g, b] = keep(&mut book().lab, [r, g, b], value);
    [r, g, b, 255]
}

/// The inks a color was picked as, 0 to 1 each.
pub fn known_inks(c: Rgba8) -> Option<[f32; 4]> {
    let all = book();
    let light = all.inks.get(&[c[0], c[1], c[2]])?;
    Some(light.map(|v| 1.0 - f32::from(v) / 65535.0))
}

/// The inks of any color: as picked, or through the profile.
pub fn inks_of(press: &Press, c: Rgba8) -> [f32; 4] {
    known_inks(c).unwrap_or_else(|| press.separate(&[to_f32(c)])[0])
}

/// Lightness, a and b a color was picked as.
pub fn known_lab(c: Rgba8) -> Option<[f32; 3]> {
    let all = book();
    let [l, a, b, _] = all
        .lab
        .get(&[c[0], c[1], c[2]])?
        .map(|v| f32::from(v) / 65535.0);
    Some(lab::numbers([l, a, b, 1.0]))
}

/// Tells a document what its colors may stand for.
pub fn teach(doc: &mut Document) {
    let all = book();
    match doc.info.mode {
        ColorMode::Cmyk if !all.inks.is_empty() => doc.learn(&all.inks),
        ColorMode::Lab if !all.lab.is_empty() => doc.learn(&all.lab),
        _ => {}
    }
}

/// The press a picture's inks are for, or the one for new pictures.
pub fn press_of(doc: Option<&Document>) -> Option<Arc<Press>> {
    let own = doc.filter(|d| d.info.mode == ColorMode::Cmyk);
    let profile = match own {
        Some(d) => d.press_profile()?,
        None => photogon_core::cms::working().cmyk.clone()?,
    };
    photogon_core::cms::press_for(&profile, photogon_core::cms::Way::default())
}

/// The color at a place of a picture, remembered as what it is made of there.
pub fn sampled(
    doc: &Document,
    at: (i32, i32),
    size: i32,
    scope: photogon_core::paint::Scope,
) -> Option<Rgba8> {
    let own = photogon_core::paint::sample_own(doc, at, size, scope);
    match (&doc.info.mode, own) {
        (ColorMode::Cmyk, Some(p)) => {
            let press = press_of(Some(doc))?;
            Some(inks(&press, [p[0], p[1], p[2], p[4]].map(|v| 1.0 - v)))
        }
        (ColorMode::Lab, Some(p)) => Some(lab_color([p[0], p[1], p[2], 1.0])),
        _ => photogon_core::paint::sample_scoped(doc, at.0, at.1, size, scope),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_mixtures_that_look_alike_stay_two() {
        let mut all = Typed::new();
        let one = keep(&mut all, [10, 20, 30], [1, 2, 3, 4]);
        let two = keep(&mut all, [10, 20, 30], [5, 6, 7, 8]);
        assert_ne!(one, two);
        assert_eq!(keep(&mut all, [10, 20, 30], [1, 2, 3, 4]), one);
        assert_eq!(all[&two], [5, 6, 7, 8]);
    }

    #[test]
    fn black_ink_alone_comes_back_as_picked() {
        let Some(press) = press_of(None) else {
            return;
        };
        let c = inks(&press, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(known_inks(c), Some([0.0, 0.0, 0.0, 1.0]));
        let mut doc = Document::new(4, 4, None);
        doc.info.mode = ColorMode::Cmyk;
        teach(&mut doc);
        assert_eq!(doc.own().ink(c), [1.0, 1.0, 1.0, 1.0, 0.0]);
    }
}
