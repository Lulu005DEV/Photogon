//! Auto-Align Layers (basic): the layers are moved, turned or bent so that
//! what they share lies on top of each other.

use kurbo::Affine;
use rayon::prelude::*;

use super::corners::{Corner, Gray, find as corners};
use super::matching::pairs;
use super::model::{Kind, Map3, SAME, apply, find, inverse, times};
use crate::doc::{Document, LayerId};
use crate::geom::IRect;
use crate::text::FontLibrary;
use crate::transform::{Deform, Quality, perspective_mesh, reveal_all, transform_layer};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Projection {
    /// Perspective where the pictures allow it, otherwise Collage.
    #[default]
    Auto,
    /// Moved, turned and scaled, not bent.
    Collage,
    /// Moved only.
    Reposition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignError {
    TooFew,
    /// No two of the layers have enough in common.
    NothingShared,
}

impl std::fmt::Display for AlignError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Self::TooFew => "Choose two or more layers that hold pictures.",
            Self::NothingShared => {
                "The layers could not be aligned: they have too little in common. \
                 Neighboring pictures should overlap by about 40%."
            }
        })
    }
}

impl std::error::Error for AlignError {}

/// Longest side of the pictures corners are looked for in.
const LONGEST: f64 = 1200.0;

pub(super) struct Seen {
    id: LayerId,
    pub(super) bounds: IRect,
    pub(super) corners: Vec<Corner>,
}

/// A layer's brightness, no bigger than it needs to be, and its corners in
/// canvas coordinates.
pub(super) fn look(doc: &Document, id: LayerId) -> Option<Seen> {
    let layer = doc.layer(id)?;
    let bounds = layer.pixel_bounds();
    if bounds.w < 40 || bounds.h < 40 {
        return None;
    }
    let by = (f64::from(bounds.w.max(bounds.h)) / LONGEST).max(1.0);
    let (w, h) = (
        (f64::from(bounds.w) / by) as usize,
        (f64::from(bounds.h) / by) as usize,
    );
    let mut data = Vec::with_capacity(w * h);
    for y in 0..h {
        let top = (y as f64 * by) as i32;
        let end = (((y + 1) as f64 * by) as i32).max(top + 1).min(bounds.h);
        let rect = IRect::new(bounds.x, bounds.y + top, bounds.w, end - top);
        let px = doc.layer_shown(layer, rect);
        for x in 0..w {
            let left = (x as f64 * by) as usize;
            let right = (((x + 1) as f64 * by) as usize).max(left + 1);
            let (mut sum, mut n) = (0.0, 0.0);
            for row in px.chunks(bounds.w as usize) {
                for p in &row[left..right.min(row.len())] {
                    sum += (0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]) * p[3];
                    n += 1.0;
                }
            }
            data.push(sum / f32::max(n, 1.0));
        }
    }
    let mut corners = corners(&Gray { w, h, data });
    for c in &mut corners {
        c.at = (
            (f64::from(c.at.0) * by + f64::from(bounds.x)) as f32,
            (f64::from(c.at.1) * by + f64::from(bounds.y)) as f32,
        );
    }
    Some(Seen {
        id,
        bounds,
        corners,
    })
}

/// Whether a map keeps the picture's shape reasonable: no mirror image, no
/// corner far away.
fn sane(m: &Map3, b: IRect) -> bool {
    let q = quad(m, b);
    let area = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let own = f64::from(b.w) * f64::from(b.h);
    (0..4).all(|i| {
        let part = area(q[i], q[(i + 1) % 4], q[(i + 2) % 4]) / own;
        (0.2..5.0).contains(&part)
    })
}

/// The same for a map between places counted from the middles, `c` being that
/// of `b`.
pub(super) fn near_enough(m: &Map3, b: IRect, c: (f64, f64)) -> bool {
    let to = [[1.0, 0.0, -c.0], [0.0, 1.0, -c.1], [0.0, 0.0, 1.0]];
    let back = [[1.0, 0.0, c.0], [0.0, 1.0, c.1], [0.0, 0.0, 1.0]];
    sane(&times(&back, &times(m, &to)), b)
}

/// Where the corners of `b` go, clockwise from the top left.
fn quad(m: &Map3, b: IRect) -> [(f64, f64); 4] {
    corners_of(b).map(|p| apply(m, p))
}

fn corners_of(b: IRect) -> [(f64, f64); 4] {
    let (x0, y0) = (f64::from(b.x), f64::from(b.y));
    let (x1, y1) = (f64::from(b.right()), f64::from(b.bottom()));
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

struct Link {
    a: usize,
    b: usize,
    /// From layer `a` to layer `b`.
    map: Map3,
    count: usize,
}

fn link(seen: &[Seen], a: usize, b: usize, how: Projection) -> Option<Link> {
    let found = pairs(&seen[a].corners, &seen[b].corners);
    let kinds: &[Kind] = match how {
        Projection::Auto => &[Kind::Plane, Kind::Similar],
        Projection::Collage => &[Kind::Similar],
        Projection::Reposition => &[Kind::Shift],
    };
    kinds.iter().find_map(|&kind| {
        let (map, count) = find(kind, &found)?;
        sane(&map, seen[a].bounds).then_some(Link { a, b, map, count })
    })
}

/// Aligns `ids` to one of them: the one whose position is locked, or else the
/// one that has most in common with the others. Layers that match nothing
/// stay where they are and are named in the result.
pub fn auto_align(
    doc: &mut Document,
    ids: &[LayerId],
    how: Projection,
    fonts: &mut FontLibrary,
) -> Result<Vec<String>, AlignError> {
    let seen: Vec<Seen> = ids.par_iter().filter_map(|&id| look(doc, id)).collect();
    if seen.len() < 2 {
        return Err(AlignError::TooFew);
    }
    let each: Vec<(usize, usize)> = (0..seen.len())
        .flat_map(|a| (a + 1..seen.len()).map(move |b| (a, b)))
        .collect();
    let mut links: Vec<Link> = each
        .par_iter()
        .filter_map(|&(a, b)| link(&seen, a, b, how))
        .collect();
    links.sort_by_key(|l| std::cmp::Reverse(l.count));
    let ties = |n: usize| -> usize {
        let mine = links.iter().filter(|l| l.a == n || l.b == n);
        mine.map(|l| l.count).sum()
    };
    let locked = |s: &Seen| doc.layer(s.id).is_some_and(|l| l.props.locks.position);
    let first = seen
        .iter()
        .position(locked)
        .or_else(|| (0..seen.len()).max_by_key(|&n| (ties(n), std::cmp::Reverse(n))))
        .filter(|&n| ties(n) > 0)
        .ok_or(AlignError::NothingShared)?;
    // Out from the first one, always along the surest link.
    let mut maps: Vec<Option<Map3>> = seen.iter().map(|_| None).collect();
    maps[first] = Some(SAME);
    while let Some((to, map)) = links.iter().find_map(|l| match (&maps[l.a], &maps[l.b]) {
        (None, Some(b)) => Some((l.a, times(b, &l.map))),
        (Some(a), None) => Some((l.b, times(a, &inverse(&l.map)?))),
        _ => None,
    }) {
        maps[to] = Some(map);
    }
    let mut left = Vec::new();
    for (n, (one, map)) in seen.iter().zip(&maps).enumerate() {
        match map {
            Some(_) if n == first => {}
            Some(m) => move_layer(doc, one, m, how, fonts),
            None => {
                let name = doc.layer(one.id).map(|l| l.props.name.clone());
                left.extend(name);
            }
        }
    }
    reveal_all(doc);
    Ok(left)
}

fn move_layer(doc: &mut Document, one: &Seen, m: &Map3, how: Projection, fonts: &mut FontLibrary) {
    let deform = if how == Projection::Reposition {
        // Whole pixels, so that nothing gets softer.
        Deform::from(Affine::translate((m[0][2].round(), m[1][2].round())))
    } else if m[2][0].abs() < 1e-12 && m[2][1].abs() < 1e-12 {
        Deform::from(Affine::new([
            m[0][0], m[1][0], m[0][1], m[1][1], m[0][2], m[1][2],
        ]))
    } else {
        let from = corners_of(one.bounds);
        match perspective_mesh(one.bounds, &from, &quad(m, one.bounds), 40) {
            Some(mesh) => mesh.into(),
            None => return,
        }
    };
    transform_layer(doc, one.id, deform, Quality::Final, fonts);
}
