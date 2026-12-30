//! Optical kerning (basic): letter pairs are spaced by the white between
//! their outlines instead of by the font's own kerning table. The numbers put
//! the letters of a line by Photoshop 2026 within a pixel of its places.

use std::collections::HashMap;

use cosmic_text::{CacheKey, FontSystem, SwashCache, fontdb};
use kurbo::{ParamCurve, PathSeg};

use super::layout::Raw;
use super::outline::glyph_path;
use super::style::Styled;

/// Horizontal bands from the descenders to the ascenders.
const BANDS: usize = 24;
const TOP: f64 = -0.8;
const BOTTOM: f64 = 0.25;
/// White deeper than this past the closest point counts no further (ems).
const DEPTH: f64 = 0.10;
/// The white two straight stems are given (ems).
const TARGET: f64 = 0.14;
/// How much of the way to that a pair is moved.
const PULL: f64 = 0.5;

type Key = (fontdb::ID, u16, u16);

/// The white on each side of a glyph per band, in ems; `None` where the
/// band holds no ink.
#[derive(Clone)]
struct Profile {
    left: [Option<f64>; BANDS],
    right: [Option<f64>; BANDS],
}

#[derive(Default)]
pub struct Profiles(HashMap<Key, Option<Profile>>);

fn measure(
    system: &mut FontSystem,
    cache: &mut SwashCache,
    key: CacheKey,
    advance: f64,
) -> Option<Profile> {
    let size = f64::from(f32::from_bits(key.font_size_bits));
    let path = glyph_path(cache.get_outline_commands(system, key)?);
    let mut p = Profile {
        left: [None; BANDS],
        right: [None; BANDS],
    };
    for seg in path.segments() {
        let steps = if matches!(seg, PathSeg::Line(_)) {
            24
        } else {
            12
        };
        for i in 0..=steps {
            let at = seg.eval(f64::from(i) / f64::from(steps));
            let (x, y) = (at.x / size, at.y / size);
            let band = (y - TOP) / (BOTTOM - TOP) * BANDS as f64;
            if !(0.0..BANDS as f64).contains(&band) {
                continue;
            }
            let b = band as usize;
            p.left[b] = Some(p.left[b].map_or(x, |v| v.min(x)));
            let gap = advance / size - x;
            p.right[b] = Some(p.right[b].map_or(gap, |v| v.min(gap)));
        }
    }
    p.left.iter().any(Option::is_some).then_some(p)
}

/// The average white between two glyphs set side by side.
fn white(a: &Profile, b: &Profile) -> Option<f64> {
    let gaps: Vec<f64> = (0..BANDS)
        .filter(|&i| a.right[i].is_some() || b.left[i].is_some())
        .map(|i| match (a.right[i], b.left[i]) {
            (Some(r), Some(l)) => r + l,
            _ => f64::INFINITY,
        })
        .collect();
    let near = gaps.iter().copied().fold(f64::INFINITY, f64::min);
    if !near.is_finite() {
        return None;
    }
    let total: f64 = gaps.iter().map(|g| (g - near).min(DEPTH)).sum();
    Some(near + total / gaps.len() as f64)
}

/// Changes the advances of `raws` wherever both letters of a pair ask for
/// optical kerning.
pub(super) fn adjust(
    system: &mut FontSystem,
    cache: &mut SwashCache,
    profiles: &mut Profiles,
    styled: &Styled,
    raws: &mut [Raw],
) {
    let wants = |r: &Raw| {
        styled.palette[r.style].optical
            && styled.chars[r.chars.clone()]
                .iter()
                .all(|c| !c.is_whitespace())
    };
    let mut of = |r: &Raw| {
        let key = (r.key.font_id, r.key.glyph_id, r.key.font_weight.0);
        let st = &styled.palette[r.style];
        let natural = f64::from(r.advance - st.tracking / 1000.0 * st.size);
        profiles
            .0
            .entry(key)
            .or_insert_with(|| measure(system, cache, r.key, natural))
            .clone()
    };
    for i in 1..raws.len() {
        if !wants(&raws[i - 1]) || !wants(&raws[i]) {
            continue;
        }
        let (Some(a), Some(b)) = (of(&raws[i - 1]), of(&raws[i])) else {
            continue;
        };
        if let Some(w) = white(&a, &b) {
            let by = ((TARGET - w) * PULL).clamp(-0.18, 0.08);
            raws[i - 1].advance += by as f32 * styled.palette[raws[i - 1].style].size;
        }
    }
}
