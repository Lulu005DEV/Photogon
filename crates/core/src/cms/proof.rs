//! What a soft proof imitates: a press or a screen, or eyes that see fewer
//! colors.

use std::sync::Arc;

use super::{Intent, Profile, working};
use crate::depth::Px;
use crate::transfer::{linear_to_srgb, srgb_to_linear};

/// Which part of a print is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shows {
    #[default]
    Everything,
    /// One ink as gray: cyan, magenta, yellow or black.
    Plate(u8),
    WithoutBlack,
}

/// Eyes without one kind of cone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eyes {
    /// Without the cones for long waves: red looks dark.
    Protanopia,
    /// Without those for middle waves, which is more common.
    Deuteranopia,
}

impl Eyes {
    /// From Viénot, Brettel and Mollon, "Digital video colourmaps for checking
    /// the legibility of displays by dichromats" (1999), for linear sRGB.
    fn matrix(self) -> [[f32; 3]; 3] {
        match self {
            Self::Protanopia => [
                [0.112_38, 0.887_62, 0.0],
                [0.112_38, 0.887_62, 0.0],
                [0.004_01, -0.004_01, 1.0],
            ],
            Self::Deuteranopia => [
                [0.292_75, 0.707_25, 0.0],
                [0.292_75, 0.707_25, 0.0],
                [-0.022_34, 0.022_34, 1.0],
            ],
        }
    }

    /// Turns sRGB pixels into what looks the same to both kinds of eyes.
    pub fn see(self, block: &mut [Px]) {
        let m = self.matrix();
        for p in block {
            let light = [p[0], p[1], p[2]].map(srgb_to_linear);
            let out = m.map(|r| r[0] * light[0] + r[1] * light[1] + r[2] * light[2]);
            let [r, g, b] = out.map(|v| linear_to_srgb(v.clamp(0.0, 1.0)));
            *p = [r, g, b, p[3]];
        }
    }
}

/// The device a soft proof imitates.
#[derive(Clone, Debug)]
pub struct ProofSetup {
    pub profile: Profile,
    pub intent: Intent,
    pub black_point: bool,
    /// Send a CMYK picture's inks to the press as they are.
    pub numbers: bool,
    /// Show white as the paper's color.
    pub paper: bool,
    /// Show black as dark as the ink is, not as the screen can. Off at first,
    /// so that a proof keeps its contrast.
    pub black_ink: bool,
    pub shows: Shows,
    /// Instead of all that: what these eyes see.
    pub eyes: Option<Eyes>,
}

impl PartialEq for ProofSetup {
    fn eq(&self, other: &Self) -> bool {
        let rest = |p: &Self| {
            let on = (p.black_point, p.numbers, p.paper, p.black_ink);
            (p.intent, on, p.shows, p.eyes)
        };
        rest(self) == rest(other) && Arc::ptr_eq(self.profile.bytes(), other.profile.bytes())
    }
}

impl ProofSetup {
    pub fn new(profile: Profile, intent: Intent) -> Self {
        Self {
            profile,
            intent,
            black_point: true,
            numbers: false,
            paper: false,
            black_ink: false,
            shows: Shows::Everything,
            eyes: None,
        }
    }
}

/// The proof setup a window starts with: the CMYK working space (or sRGB if
/// there is none) with relative colorimetric intent.
pub fn default_proof() -> ProofSetup {
    let profile = working().cmyk.clone().unwrap_or_else(Profile::srgb);
    ProofSetup::new(profile, Intent::RelativeColorimetric)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_and_green_of_one_lightness_look_alike_to_these_eyes() {
        for eyes in [Eyes::Protanopia, Eyes::Deuteranopia] {
            let mut px = [[1.0; 4], [0.8, 0.2, 0.1, 1.0], [0.5, 0.5, 0.5, 0.3]];
            eyes.see(&mut px);
            assert!(px[0].iter().all(|v| (v - 1.0).abs() < 1e-3), "white stays");
            assert!((px[1][0] - px[1][1]).abs() < 1e-5, "no red against green");
            assert!((px[2][0] - 0.5).abs() < 1e-3 && px[2][3] == 0.3);
        }
    }
}
