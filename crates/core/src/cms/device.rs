//! The device a soft proof imitates, at work.

use std::sync::Arc;

use super::paper::Paper;
use super::{Intent, Middle, Press, Profile, ProfileError, ProofSetup, Shows, Space, Transform};
use super::{Way, press_for};
use crate::depth::Px;
use crate::rows::map;
use crate::tile::InkPx;
use crate::transfer::{linear_to_srgb, srgb_to_linear};

/// How pixels pass through a proof device: RGB to RGB, or via the four inks.
pub(super) enum Device {
    Rgb {
        to: Transform,
        back: Transform,
        screen: Transform,
    },
    Inks(Box<Inks>),
}

/// A press to print on, and how its prints are shown.
pub(super) struct Inks {
    /// From the picture's profile into what the press transforms start from.
    into: Option<Transform>,
    press: Arc<Press>,
    /// From the inks to an sRGB screen.
    screen: Arc<Press>,
    paper: Option<Paper>,
    shows: Shows,
    /// The numbers of a CMYK picture are sent to the press as they are.
    numbers: bool,
}

fn made(profile: &Profile, way: Way) -> Result<Arc<Press>, ProfileError> {
    press_for(profile, way).ok_or_else(|| {
        let name = profile.description();
        ProfileError::Conversion(format!("\"{name}\" cannot be printed with"))
    })
}

impl Device {
    pub(super) fn new(doc: &Profile, proof: &ProofSetup) -> Result<Self, ProfileError> {
        let (p, i) = (&proof.profile, proof.intent);
        if p.space() != Space::Cmyk {
            return Ok(Self::Rgb {
                to: Transform::rgb(doc, p, i)?,
                back: Transform::rgb(p, doc, i)?,
                screen: Transform::rgb(p, &Profile::srgb(), i)?,
            });
        }
        let wide = !doc.is_srgb();
        let way = Way {
            intent: i,
            black_point: proof.black_point,
            middle: if wide { Middle::Wide } else { Middle::Srgb },
        };
        let rel = Intent::RelativeColorimetric;
        let screen = Way {
            intent: rel,
            // Showing the ink's own black means not turning it into the
            // screen's.
            black_point: !(proof.black_ink || proof.paper),
            middle: Middle::Srgb,
        };
        Ok(Self::Inks(Box::new(Inks {
            into: wide
                .then(|| Transform::rgb(doc, &Profile::pro_photo(), rel))
                .transpose()?,
            press: made(p, way)?,
            screen: made(p, screen)?,
            paper: proof.paper.then(|| Paper::on_screen(p)).flatten(),
            shows: proof.shows,
            numbers: proof.numbers,
        })))
    }

    /// Whether the device can reproduce each color, give or take `most`.
    pub(super) fn cannot(&self, block: &[Px], most: f32) -> Vec<bool> {
        let mut start = block.to_vec();
        let trip = match self {
            Self::Rgb { to, back, .. } => {
                let mut trip = block.to_vec();
                to.apply(&mut trip);
                back.apply(&mut trip);
                trip
            }
            Self::Inks(inks) => {
                if let Some(into) = &inks.into {
                    into.apply(&mut start);
                }
                inks.press.shown(&inks.press.inks(&start))
            }
        };
        let far = |(a, b): (&Px, &Px)| (0..3).any(|i| (a[i] - b[i]).abs() > most);
        start.iter().zip(&trip).map(far).collect()
    }

    /// The colours as the device would show them on the screen.
    pub(super) fn show(&self, block: &mut [Px]) {
        match self {
            Self::Rgb { to, screen, .. } => {
                to.apply(block);
                screen.apply(block);
            }
            Self::Inks(inks) => {
                if let Some(into) = &inks.into {
                    into.apply(block);
                }
                let shown = inks.shown(inks.press.inks(block));
                block.copy_from_slice(&shown);
            }
        }
    }

    /// Whether the picture's own inks are to be shown as they are.
    pub(super) fn takes_numbers(&self) -> bool {
        matches!(self, Self::Inks(inks) if inks.numbers)
    }

    pub(super) fn show_numbers(&self, px: Vec<InkPx>) -> Vec<Px> {
        match self {
            Self::Inks(inks) => inks.shown(px),
            Self::Rgb { .. } => map(&px, |p| [p[0], p[1], p[2], p[3]]),
        }
    }
}

impl Inks {
    fn shown(&self, mut px: Vec<InkPx>) -> Vec<Px> {
        match self.shows {
            Shows::Plate(i) => {
                let at = [0, 1, 2, 4][usize::from(i.min(3))];
                return map(&px, |p| [p[at], p[at], p[at], p[3]]);
            }
            Shows::WithoutBlack => px.iter_mut().for_each(|p| p[4] = 1.0),
            Shows::Everything => {}
        }
        let mut out = self.screen.shown(&px);
        if let Some(paper) = &self.paper {
            for p in &mut out {
                let light = paper.seen([p[0], p[1], p[2]].map(srgb_to_linear));
                let [r, g, b] = light.map(|v| linear_to_srgb(v).clamp(0.0, 1.0));
                *p = [r, g, b, p[3]];
            }
        }
        out
    }
}

/// Sends RGB pixels through the four inks and back with the given transforms.
pub fn through_inks(block: &mut [Px], to: &Transform, back: &Transform) {
    let rgb: Vec<f32> = block.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut inks = vec![0.0; block.len() * 4];
    to.run(&rgb, &mut inks);
    let mut out = vec![0.0; rgb.len()];
    back.run(&inks, &mut out);
    for (p, c) in block.iter_mut().zip(out.chunks_exact(3)) {
        p[..3].copy_from_slice(c);
    }
}
