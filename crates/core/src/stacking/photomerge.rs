//! Photomerge: several pictures of one scene as one wide picture.

use super::falloff::falloff;
use super::fill_edges::fill_edges;
use rayon::prelude::*;

use super::align::{Projection, auto_align, look, near_enough};
use super::blend::{BlendMethod, auto_blend};
use super::matching::pairs;
use super::model::{Kind, agree, find};
use super::roll::{Surface, reach, roll};
use super::turn::{Cameras, Shared, turned};
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::text::FontLibrary;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    #[default]
    Auto,
    Perspective,
    Cylindrical,
    Spherical,
    /// Moved, turned and scaled.
    Collage,
    /// Moved only.
    Reposition,
}

impl Layout {
    pub const ALL: [(Self, &'static str, &'static str); 6] = [
        (Self::Auto, "Auto", "Whichever fits how wide the view is"),
        (
            Self::Perspective,
            "Perspective",
            "Straight lines stay straight; for views up to about 100 degrees",
        ),
        (
            Self::Cylindrical,
            "Cylindrical",
            "As on the inside of a drum; for wide views",
        ),
        (
            Self::Spherical,
            "Spherical",
            "As on the inside of a ball; for views all round, or in several rows",
        ),
        (
            Self::Collage,
            "Collage",
            "Moved, turned and scaled, not bent",
        ),
        (Self::Reposition, "Reposition", "Only moved"),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Merge {
    pub layout: Layout,
    /// Each layer gets a mask, and their tones are evened out.
    pub blend: bool,
    pub vignette: bool,
    pub distortion: bool,
    /// Fills the empty edges from the picture.
    pub fill: bool,
}

impl Default for Merge {
    fn default() -> Self {
        Self {
            layout: Layout::Auto,
            blend: true,
            vignette: false,
            distortion: false,
            fill: false,
        }
    }
}

/// Merges the layers `ids`, each one picture. What to tell the person.
pub fn photomerge(
    doc: &mut Document,
    ids: &[LayerId],
    how: &Merge,
    fonts: &mut FontLibrary,
) -> Result<Vec<String>, super::AlignError> {
    let mut notes = Vec::new();
    let flat = match how.layout {
        Layout::Collage => Some(Projection::Collage),
        Layout::Reposition => Some(Projection::Reposition),
        _ => None,
    };
    let fallback = if let Some(flat) = flat {
        Some(flat)
    } else {
        match turned_together(doc, ids, how) {
            Some(left) => {
                notes.extend(left);
                None
            }
            None => {
                notes.push(
                    "The pictures do not look as if the camera was only turned between them, so \
                     they were laid out as a collage."
                        .into(),
                );
                Some(Projection::Collage)
            }
        }
    };
    if let Some(way) = fallback {
        let left = auto_align(doc, ids, way, fonts)?;
        let note = |n: String| format!("{n} matched none of the others.");
        notes.extend(left.into_iter().map(note));
    }
    let there: Vec<LayerId> = ids
        .iter()
        .copied()
        .filter(|id| doc.layer(*id).is_some())
        .collect();
    if how.blend && there.len() > 1 {
        auto_blend(doc, &there, BlendMethod::Panorama, true)?;
    }
    if how.fill && !fill_edges(doc) {
        notes.push("The edges could not be filled.".into());
    }
    Ok(notes)
}

/// Works out the cameras and draws the pictures round them. `None` when that
/// does not fit; the names of pictures that were left out otherwise.
fn turned_together(doc: &mut Document, ids: &[LayerId], how: &Merge) -> Option<Vec<String>> {
    let seen: Vec<_> = ids.par_iter().map(|&id| look(doc, id)).collect();
    let mut shared = Vec::new();
    let each: Vec<(usize, usize)> = (0..ids.len())
        .flat_map(|a| (a + 1..ids.len()).map(move |b| (a, b)))
        .collect();
    let links: Vec<_> = each
        .par_iter()
        .filter_map(|&(a, b)| {
            let (s, t) = (seen[a].as_ref()?, seen[b].as_ref()?);
            let middle = |r: IRect| {
                let (x, y) = (f64::from(r.x), f64::from(r.y));
                (x + f64::from(r.w) / 2.0, y + f64::from(r.h) / 2.0)
            };
            let (c, d) = (middle(s.bounds), middle(t.bounds));
            let mut found = pairs(&s.corners, &t.corners);
            for (p, q) in &mut found {
                *p = (p.0 - c.0, p.1 - c.1);
                *q = (q.0 - d.0, q.1 - d.1);
            }
            let (map, count) = find(Kind::Plane, &found)?;
            near_enough(&map, s.bounds, c).then_some(())?;
            let mut pairs = agree(&map, &found, 3.0);
            // Enough to be exact, and not so many that it takes long.
            let step = pairs.len().div_ceil(150);
            pairs = pairs.into_iter().step_by(step.max(1)).collect();
            Some((count, Shared { a, b, map, pairs }))
        })
        .collect();
    let mut links = links;
    links.sort_by_key(|l| std::cmp::Reverse(l.0));
    shared.extend(links.into_iter().map(|l| l.1));
    let ties = |n: usize| -> usize {
        let mine = shared.iter().filter(|l| l.a == n || l.b == n);
        mine.map(|l| l.pairs.len()).sum()
    };
    let first = (0..ids.len()).max_by_key(|n| (ties(*n), std::cmp::Reverse(*n)))?;
    if ties(first) == 0 {
        return None;
    }
    let sizes: Vec<(f64, f64)> = seen
        .iter()
        .map(|s| {
            s.as_ref().map_or((1.0, 1.0), |s| {
                (f64::from(s.bounds.w), f64::from(s.bounds.h))
            })
        })
        .collect();
    let half = sizes[first].0.max(sizes[first].1) / 2.0;
    let mut cams = Cameras::found(&shared, (ids.len(), first), half, how.distortion)?;
    if cams.worst(&shared) > half / 60.0 {
        return None;
    }
    cams.level();
    let falloff = how
        .vignette
        .then(|| falloff(doc, ids, &shared, half))
        .flatten();
    let (wide, tall) = reach(&cams, &sizes);
    let kind = match how.layout {
        Layout::Perspective => Surface::Plane,
        Layout::Cylindrical => Surface::Cylinder,
        Layout::Spherical => Surface::Sphere,
        _ if tall > 1.75 => Surface::Sphere,
        _ if wide > 1.75 => Surface::Cylinder,
        _ => Surface::Plane,
    };
    let left: Vec<String> = ids
        .iter()
        .zip(&cams.turns)
        .filter(|(_, t)| t.is_none())
        .filter_map(|(id, _)| doc.layer(*id).map(|l| l.props.name.clone()))
        .map(|n| format!("{n} matched none of the others and was left out."))
        .collect();
    roll(doc, ids, &cams, kind, falloff).then_some(left)
}

impl Cameras {
    /// How far off the pairs are that are off more than most, in pixels.
    fn worst(&self, shared: &[Shared]) -> f64 {
        let mut all = Vec::new();
        for s in shared {
            if let (Some(a), Some(b)) = (&self.turns[s.a], &self.turns[s.b]) {
                for (p, q) in &s.pairs {
                    let (u, v) = (turned(a, self.ray(*p)), turned(b, self.ray(*q)));
                    let d = (0..3).map(|i| (u[i] - v[i]).powi(2)).sum::<f64>();
                    all.push(d.sqrt() * self.focal);
                }
            }
        }
        all.sort_by(f64::total_cmp);
        all.get(all.len() * 3 / 4).copied().unwrap_or(f64::MAX)
    }
}
