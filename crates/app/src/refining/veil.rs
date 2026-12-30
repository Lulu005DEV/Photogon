//! The picture laid over the canvas that shows what is selected: it covers
//! what is not, more or less, in the way the look asks for.

use egui::{Color32, ColorImage};

use super::{Look, Prefs};

/// What the veil is made from, all at the preview's size.
pub struct Cloth<'a> {
    pub w: usize,
    pub h: usize,
    pub mask: &'a [u8],
    /// Only the band that was fitted stays visible.
    pub band: Option<&'a [u8]>,
    /// The layers below, for On Layers.
    pub below: &'a [[f32; 4]],
    pub checker: [[u8; 3]; 2],
    pub red: [u8; 3],
}

fn mix(a: u8, b: f32, t: f32) -> u8 {
    (f32::from(a) + (b * 255.0 - f32::from(a)) * t).round() as u8
}

fn tinted(c: [u8; 3], cover: f32) -> Color32 {
    let a = (cover.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], a)
}

/// Squares of the checkerboard, about a hundred across.
fn square(w: usize, h: usize) -> usize {
    (w.max(h) / 100).max(4)
}

pub fn weave(cloth: &Cloth, prefs: Prefs) -> ColorImage {
    let (w, h) = (cloth.w, cloth.h);
    let side = square(w, h);
    let cover = prefs.cover();
    let checker = |i: usize| cloth.checker[(i % w / side + i / w / side) % 2];
    let pixels = (0..w * h)
        .map(|i| {
            if cloth.band.is_some_and(|b| b[i] == 0) {
                return Color32::BLACK;
            }
            let hidden = 1.0 - f32::from(cloth.mask[i]) / 255.0;
            match prefs.look {
                Look::MarchingAnts => Color32::TRANSPARENT,
                Look::OnionSkin => tinted(checker(i), hidden * cover),
                Look::Overlay => tinted(cloth.red, hidden * cover),
                Look::OnBlack => tinted([0; 3], hidden * cover),
                Look::OnWhite => tinted([255; 3], hidden * cover),
                Look::BlackWhite => Color32::from_gray(cloth.mask[i]),
                Look::OnLayers => {
                    let ([r, g, b, a], c) = (cloth.below[i], checker(i));
                    tinted([mix(c[0], r, a), mix(c[1], g, a), mix(c[2], b, a)], hidden)
                }
            }
        })
        .collect();
    ColorImage::new([w, h], pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cloth<'a>(mask: &'a [u8], below: &'a [[f32; 4]]) -> Cloth<'a> {
        Cloth {
            w: 640,
            h: 420,
            mask,
            band: None,
            below,
            checker: [[205; 3], [160; 3]],
            red: [255, 0, 0],
        }
    }

    #[test]
    fn each_look_covers_what_is_not_selected() {
        let mut mask = vec![0u8; 640 * 420];
        mask[..640 * 200].fill(255);
        let below = vec![[0.0, 0.0, 1.0, 1.0]; 640 * 420];
        let cloth = cloth(&mask, &below);
        let (inside, outside) = (640 * 100 + 300, 640 * 300 + 300);
        let look = |look| {
            let prefs = Prefs {
                look,
                ..Prefs::default()
            };
            let made = weave(&cloth, prefs);
            (made.pixels()[inside], made.pixels()[outside])
        };
        let clear = Color32::TRANSPARENT;
        assert_eq!(look(Look::MarchingAnts), (clear, clear));
        assert_eq!(look(Look::OnBlack), (clear, Color32::BLACK));
        assert_eq!(look(Look::OnWhite), (clear, Color32::WHITE));
        assert_eq!(look(Look::BlackWhite), (Color32::WHITE, Color32::BLACK));
        assert_eq!(look(Look::OnLayers), (clear, Color32::BLUE));
        let (shown, red) = look(Look::Overlay);
        assert_eq!(shown, clear);
        assert_eq!((red.r(), red.g(), red.a()), (128, 0, 128), "half red");
        let (shown, skin) = look(Look::OnionSkin);
        assert_eq!((shown, skin.a()), (clear, 128));
    }

    #[test]
    fn show_edge_blacks_out_all_but_the_band() {
        let mask = vec![255u8; 640 * 420];
        let mut band = vec![0u8; 640 * 420];
        band[640 * 50..640 * 60].fill(255);
        let mut cloth = cloth(&mask, &[]);
        cloth.band = Some(&band);
        let made = weave(&cloth, Prefs::default());
        assert_eq!(made.pixels()[640 * 55], Color32::TRANSPARENT);
        assert_eq!(made.pixels()[640 * 100], Color32::BLACK);
    }
}
