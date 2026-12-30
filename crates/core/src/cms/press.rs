//! From colors to the four inks of a press and back, by its profile.
//!
//! The darkest a press prints is not quite black. With black point
//! compensation, dark colors are moved up to it on the way there and down
//! again on the way back, so that black prints as the darkest there is and
//! shadows stay apart. It scales linear light, which is the same as scaling XYZ
//! as Adobe's paper on it does, because the black point is taken as neutral.

use std::sync::{Arc, Mutex, OnceLock};

use rayon::prelude::*;

use super::paper::Paper;
use super::{Intent, Middle, Profile, ProfileError, Transform, Way, through_inks};
use crate::depth::Px;
use crate::tile::InkPx;

/// One channel's values, bent. Read between the steps.
struct Bend(Vec<f32>);

const STEPS: usize = 4096;

impl Bend {
    fn of(f: impl Fn(f32) -> f32) -> Self {
        Self((0..=STEPS).map(|i| f(i as f32 / STEPS as f32)).collect())
    }

    fn at(&self, v: f32) -> f32 {
        let x = v.clamp(0.0, 1.0) * STEPS as f32;
        let i = (x as usize).min(STEPS - 1);
        let t = x - i as f32;
        self.0[i] * (1.0 - t) + self.0[i + 1] * t
    }
}

/// Transforms between an RGB (sRGB unless `Way` says otherwise) and the inks
/// of one press profile.
pub struct Press {
    pub profile: Profile,
    to_inks: Transform,
    from_inks: Transform,
    /// Up to the darkest the press prints, and back down.
    ends: Option<Box<(Bend, Bend)>>,
    /// The paper's color, for absolute colorimetric.
    paper: Option<Paper>,
    middle: Middle,
}

/// The light of the press's darkest color: what black becomes on paper. It is
/// taken as a gray, so that the correction shifts no hues.
fn darkest(to: &Transform, back: &Transform, middle: Middle) -> f32 {
    let mut inks = [0.0; 4];
    to.run(&[0.0; 3], &mut inks);
    let mut out = [0.0; 3];
    back.run(&inks.map(|v| v.clamp(0.0, 1.0)), &mut out);
    let share = middle.to_xyz()[1];
    let light = |(v, s): (&f32, f32)| middle.light(v.clamp(0.0, 1.0)) * s;
    out.iter().zip(share).map(light).sum()
}

/// Pixels handed to one processor at a time.
const CHUNK: usize = 1 << 14;

impl Press {
    pub fn new(profile: Profile, way: Way) -> Result<Self, ProfileError> {
        let m = way.middle;
        let rgb = m.profile();
        let to_inks = Transform::to_cmyk(&rgb, &profile, way.intent)?;
        let from_inks = Transform::from_cmyk(&profile, &rgb, way.intent)?;
        let absolute = way.intent == Intent::AbsoluteColorimetric;
        let paper = absolute.then(|| Paper::of(&profile, m.to_xyz())).flatten();
        let ends = (way.black_point && !absolute).then(|| {
            let dark = darkest(&to_inks, &from_inks, m);
            let up = Bend::of(|v| m.coded(m.light(v) * (1.0 - dark) + dark));
            let down = Bend::of(|v| m.coded(((m.light(v) - dark) / (1.0 - dark)).max(0.0)));
            Box::new((up, down))
        });
        Ok(Self {
            profile,
            to_inks,
            from_inks,
            ends,
            paper,
            middle: m,
        })
    }

    /// Pulls colors into what the press can print: a trip to the inks and
    /// back, which clips whatever is out of gamut.
    pub fn clip(&self, block: &mut [Px]) {
        through_inks(block, &self.to_inks, &self.from_inks);
    }

    fn lay(&self, rgb: &mut [f32], back: bool) {
        if let Some(paper) = &self.paper {
            let turn = |v| if back { paper.seen(v) } else { paper.back(v) };
            for p in rgb.as_chunks_mut::<3>().0 {
                let light = turn(p.map(|v| self.middle.light(v)));
                *p = light.map(|v| self.middle.coded(v.clamp(0.0, 1.0)));
            }
        }
        let Some(ends) = &self.ends else {
            return;
        };
        let bend = if back { &ends.1 } else { &ends.0 };
        for v in rgb {
            *v = bend.at(*v);
        }
    }

    /// How these amounts of the four inks look, as sRGB.
    pub fn printed(&self, inks: [f32; 4]) -> [f32; 3] {
        let mut rgb = [0.0; 3];
        self.from_inks.run(&inks, &mut rgb);
        self.lay(&mut rgb, true);
        rgb.map(|v| v.clamp(0.0, 1.0))
    }

    /// Cyan, magenta, yellow and black amounts (0..1) for each pixel.
    pub fn separate(&self, block: &[Px]) -> Vec<[f32; 4]> {
        self.inks(block)
            .into_iter()
            .map(|p| [p[0], p[1], p[2], p[4]].map(|v| 1.0 - v))
            .collect()
    }

    /// sRGB pixels as the pixels of a CMYK picture.
    pub fn inks(&self, block: &[Px]) -> Vec<InkPx> {
        let each = block.par_chunks(CHUNK).flat_map_iter(|part| {
            let mut rgb: Vec<f32> = part.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
            self.lay(&mut rgb, false);
            let mut inks = vec![0.0; part.len() * 4];
            self.to_inks.run(&rgb, &mut inks);
            let light = |v: f32| (1.0 - v).clamp(0.0, 1.0);
            let four = inks.as_chunks::<4>().0.to_vec();
            four.into_iter()
                .zip(part)
                .map(move |([c, m, y, k], p)| [light(c), light(m), light(y), p[3], light(k)])
        });
        each.collect()
    }

    /// Pixels of a CMYK picture as sRGB.
    pub fn shown(&self, block: &[InkPx]) -> Vec<Px> {
        let each = block.par_chunks(CHUNK).flat_map_iter(|part| {
            let amount = |v: f32| (1.0 - v).clamp(0.0, 1.0);
            let inks: Vec<f32> = part
                .iter()
                .flat_map(|p| [p[0], p[1], p[2], p[4]].map(amount))
                .collect();
            let mut rgb = vec![0.0; part.len() * 3];
            self.from_inks.run(&inks, &mut rgb);
            self.lay(&mut rgb, true);
            let three = rgb.as_chunks::<3>().0.to_vec();
            three.into_iter().zip(part).map(|([r, g, b], p)| {
                [
                    r.clamp(0.0, 1.0),
                    g.clamp(0.0, 1.0),
                    b.clamp(0.0, 1.0),
                    p[3],
                ]
            })
        });
        each.collect()
    }
}

/// The shipped press profile without black point compensation, as Photogon
/// 0.3.3 and earlier separated for it, or `None` if it cannot be used.
pub fn press() -> Option<Arc<Press>> {
    static PRESS: OnceLock<Option<Arc<Press>>> = OnceLock::new();
    PRESS
        .get_or_init(|| {
            let way = Way {
                black_point: false,
                ..Way::plain()
            };
            press_for(&Profile::press_cmyk().ok()?, way)
        })
        .clone()
}

/// How many profiles are kept ready.
const KEPT: usize = 6;

type Kept = Vec<(Arc<Vec<u8>>, Way, Arc<Press>)>;

/// The transforms of a press profile. Making them takes a moment, so the
/// last few are kept.
pub fn press_for(profile: &Profile, way: Way) -> Option<Arc<Press>> {
    static READY: Mutex<Kept> = Mutex::new(Vec::new());
    let mut ready = READY.lock().unwrap_or_else(|e| e.into_inner());
    let same = |b: &Arc<Vec<u8>>| Arc::ptr_eq(b, profile.bytes()) || b == profile.bytes();
    if let Some(i) = ready.iter().position(|(b, w, _)| *w == way && same(b)) {
        let found = ready.remove(i);
        let press = found.2.clone();
        ready.push(found);
        return Some(press);
    }
    let press = Arc::new(Press::new(profile.clone(), way).ok()?);
    if ready.len() >= KEPT {
        ready.remove(0);
    }
    ready.push((profile.bytes().clone(), way, press.clone()));
    Some(press)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "press_tests.rs"]
mod tests;
