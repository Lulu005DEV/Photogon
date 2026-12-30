//! Single colours against a press: their inks, whether they can be printed
//! and the nearest colour that can. For the Color Picker and the Info panel.

use super::{GAMUT_TOLERANCE, Intent, Profile, ProfileError, ProofSetup, Space, Transform};
use crate::color::Rgba8;
use crate::transfer::{linear_to_srgb, srgb_to_linear};

/// The way from a document's colours to the four inks of a press and back.
///
/// The darkest a press prints is not quite black. Dark colours are moved up
/// to it on the way there and down again on the way back (black point
/// compensation), so that black prints as black and shadows stay apart.
pub struct PrintColors {
    to: Transform,
    back: Transform,
    /// The press's darkest colour, in linear light.
    darkest: [f32; 3],
}

fn unit(c: Rgba8) -> [f32; 3] {
    [0, 1, 2].map(|i| f32::from(c[i]) / 255.0)
}

fn bytes(c: [f32; 3]) -> Rgba8 {
    let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    [r, g, b, 255]
}

impl PrintColors {
    /// For colours in the profile `doc`, printed as `proof` says. When the
    /// proof is not for a press, the press profile Photogon ships is used.
    pub fn new(doc: &Profile, proof: &ProofSetup) -> Result<Self, ProfileError> {
        let (press, intent) = if proof.profile.space() == Space::Cmyk {
            (proof.profile.clone(), proof.intent)
        } else {
            (
                super::working()
                    .cmyk
                    .clone()
                    .map_or_else(Profile::press_cmyk, Ok)?,
                Intent::RelativeColorimetric,
            )
        };
        let mut this = Self {
            to: Transform::to_cmyk(doc, &press, intent)?,
            back: Transform::from_cmyk(&press, doc, intent)?,
            darkest: [0.0; 3],
        };
        // The tables in a profile are coarse, so the darkest colour itself may
        // come back a little lighter; a few turns settle that.
        for _ in 0..6 {
            let mut inks = [0.0; 4];
            this.to.run(&this.darkest.map(linear_to_srgb), &mut inks);
            let mut out = [0.0; 3];
            this.back.run(&inks.map(|v| v.clamp(0.0, 1.0)), &mut out);
            this.darkest = out.map(|v| srgb_to_linear(v.clamp(0.0, 1.0)));
        }
        Ok(this)
    }

    /// A colour's inks, and the colour they print as.
    fn trip(&self, c: [f32; 3]) -> ([f32; 3], [f32; 4]) {
        let mut inks = [0.0; 4];
        let lifted = [0, 1, 2].map(|i| {
            let k = self.darkest[i];
            linear_to_srgb(srgb_to_linear(c[i]) * (1.0 - k) + k)
        });
        self.to.run(&lifted, &mut inks);
        let inks = inks.map(|v| v.clamp(0.0, 1.0));
        (self.printed(inks), inks)
    }

    fn printed(&self, inks: [f32; 4]) -> [f32; 3] {
        let mut out = [0.0; 3];
        self.back.run(&inks, &mut out);
        [0, 1, 2].map(|i| {
            let k = self.darkest[i];
            let light = srgb_to_linear(out[i].clamp(0.0, 1.0));
            linear_to_srgb(((light - k) / (1.0 - k)).max(0.0))
        })
    }

    /// Cyan, magenta, yellow and black, 0 to 100.
    pub fn inks(&self, c: Rgba8) -> [f32; 4] {
        self.trip(unit(c)).1.map(|v| v * 100.0)
    }

    /// The colour four inks print as.
    pub fn from_inks(&self, inks: [f32; 4]) -> Rgba8 {
        bytes(self.printed(inks.map(|v| (v / 100.0).clamp(0.0, 1.0))))
    }

    /// The nearest colour the press can print.
    pub fn nearest(&self, c: Rgba8) -> Rgba8 {
        bytes(self.trip(unit(c)).0)
    }

    pub fn can_print(&self, c: Rgba8) -> bool {
        let (asked, got) = (unit(c), self.trip(unit(c)).0);
        (0..3).all(|i| (asked[i] - got[i]).abs() <= GAMUT_TOLERANCE)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::default_proof;
    use super::*;

    #[test]
    fn a_bright_blue_cannot_be_printed_and_its_nearest_colour_can() {
        let p = PrintColors::new(&Profile::srgb(), &default_proof()).unwrap();
        let blue = [0, 0, 255, 255];
        assert!(!p.can_print(blue));
        let near = p.nearest(blue);
        assert_ne!(near, blue);
        assert!(p.can_print(near), "{near:?}");
        assert!(p.can_print([128, 128, 128, 255]));
        let again = p.nearest(near);
        assert!((0..3).all(|i| again[i].abs_diff(near[i]) <= 5), "{again:?}");
    }

    #[test]
    fn black_and_every_grey_print() {
        let p = PrintColors::new(&Profile::srgb(), &default_proof()).unwrap();
        for v in (0..=250).step_by(10) {
            let grey = [v, v, v, 255];
            assert!(p.can_print(grey), "{v}: {:?}", p.nearest(grey));
        }
        assert!(p.inks([0, 0, 0, 255])[3] > 80.0, "mostly black ink");
    }

    #[test]
    fn inks_go_both_ways() {
        let p = PrintColors::new(&Profile::srgb(), &default_proof()).unwrap();
        let white = p.inks([255; 4]);
        assert!(white.iter().all(|v| *v < 2.0), "{white:?}");
        let paper = p.from_inks([0.0; 4]);
        assert!(paper[..3].iter().all(|v| *v > 245), "{paper:?}");
        let c = [180, 90, 60, 255];
        let back = p.from_inks(p.inks(c));
        assert!((0..3).all(|i| back[i].abs_diff(c[i]) <= 5), "{back:?}");
    }
}
