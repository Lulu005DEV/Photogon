//! Vertical type (BASIC): characters stacked in columns, the first column on
//! the right and later ones to its left. Letters stand upright or lie on
//! their side. There is no wrapping, no
//! justification and no vertical glyph substitution; real vertical shaping
//! is not something cosmic-text does.

use std::ops::Range;

use super::layout::{Glyph, Layout, Line, Raw};
use super::lines::is_wide;
use super::style::Styled;
use crate::doc::TextSpec;

/// Where the first character's baseline sits below the top of its cell.
const ASCENT: f32 = 0.85;

/// Lays out one paragraph as a column centred on `x`. Returns the column's
/// width (its line spacing).
pub(super) fn column(
    out: &mut Layout,
    spec: &TextSpec,
    styled: &Styled,
    range: Range<usize>,
    raws: &[Raw],
    x: f32,
) -> f32 {
    let nominal = raws
        .iter()
        .map(|r| styled.palette[r.style].nominal)
        .fold(0.0, f32::max);
    let nominal = if nominal > 0.0 { nominal } else { spec.size };
    let fixed = raws
        .iter()
        .map(|r| styled.palette[r.style].leading)
        .fold(0.0, f32::max);
    let pitch = if fixed > 0.0 {
        fixed
    } else {
        nominal * spec.leading.clamp(0.5, 5.0)
    };
    let mut y = 0.0;
    let from = range.start;
    let mut carets = vec![0.0; range.len() + 1];
    for r in raws {
        let st = &styled.palette[r.style];
        // The advance includes the letter spacing added after the glyph.
        let natural = (r.advance - st.tracking / 1000.0 * st.size) * st.h_scale;
        let lying = spec.sideways && !r.chars.clone().any(|c| is_wide(styled.chars[c]));
        // The middle of the capitals is the middle of the column.
        let capital = st.face.as_ref().map_or(0.7, |f| f.face.capital());
        let half = capital * st.size * st.v_scale / 2.0;
        let (at, cell) = if lying {
            let at = (x - half + st.baseline - r.dy, y);
            (at, r.advance * st.h_scale)
        } else {
            let at = (x - natural / 2.0, y + ASCENT * st.size - st.baseline + r.dy);
            (at, st.size * (1.0 + st.tracking / 1000.0))
        };
        out.glyphs.push(Glyph {
            key: r.key,
            x: at.0,
            y: at.1,
            sx: st.h_scale,
            sy: st.v_scale,
            style: r.style,
            advance: natural,
            lying,
            chars: r.chars.clone(),
        });
        let n = r.chars.len().max(1) as f32;
        for (t, c) in r.chars.clone().enumerate() {
            if let Some(slot) = carets.get_mut(c - from) {
                *slot = y + cell * t as f32 / n;
            }
        }
        y += cell;
    }
    if let Some(last) = carets.last_mut() {
        *last = y;
    }
    out.lines.push(Line {
        chars: range,
        baseline: x,
        top: x - pitch / 2.0,
        bottom: x + pitch / 2.0,
        x0: 0.0,
        x1: y,
        carets,
        hidden: false,
    });
    pitch
}
