//! Underline and strikethrough.

use std::ops::Range;

use super::faces::Rules;
use super::layout::{Bar, Layout};
use super::style::Styled;

/// Underline and strikethrough rules for the glyphs `span` of one line.
pub(super) fn bars(out: &mut Layout, styled: &Styled, span: Range<usize>, baseline: f32) {
    let mut i = span.start;
    while i < span.end {
        let style = out.glyphs[i].style;
        let mut j = i + 1;
        while j < span.end && out.glyphs[j].style == style {
            j += 1;
        }
        let st = &styled.palette[style];
        let (x0, x1) = (
            out.glyphs[i].x,
            out.glyphs[j - 1].x + out.glyphs[j - 1].advance,
        );
        let shift = baseline - st.baseline;
        // Photoshop has the underline of a reference file one thickness lower
        // than its font says, and the strikethrough where the font says.
        let rules = st
            .face
            .as_ref()
            .map_or_else(Rules::default, |f| f.face.rules);
        let part = |v: f32| v / 10_000.0 * st.size;
        let thick = part(f32::from(rules.thick));
        let under = part(f32::from(rules.under)) + 1.5 * thick;
        let through = -part(f32::from(rules.through));
        for (on, at) in [(st.underline, under), (st.strike, through)] {
            if on {
                out.bars.push(Bar {
                    x0,
                    x1,
                    y: shift + at,
                    h: thick.max(1.0),
                    style,
                });
            }
        }
        i = j;
    }
}
