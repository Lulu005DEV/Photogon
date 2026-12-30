//! What a paragraph is set with: the room of its lines, where words may be
//! split, and how far apart its lines are.

use std::ops::Range;

use super::compose::How;
use super::hyphen;
use super::layout::Raw;
use super::lines::Item;
use super::style::{Resolved, Styled};
use crate::doc::{ParaStyle, TextAlign, TextSpec};

/// Fraction of the size above the baseline that a line occupies.
pub(super) const ASCENT: f32 = 0.85;

pub(super) struct Setting<'a> {
    pub spec: &'a TextSpec,
    pub styled: &'a Styled,
    pub raws: &'a [Raw],
    pub items: Vec<Item>,
    pub cum: Vec<f32>,
    pub para: ParaStyle,
    pub align: TextAlign,
    /// Which paragraph this is, and its characters.
    pub n: usize,
    pub range: Range<usize>,
}

/// How tall a line is.
pub(super) struct Tall {
    /// From the baseline before it.
    pub below: f32,
    pub nominal: f32,
}

pub(super) fn wide(styled: &Styled, raw: &Raw) -> f32 {
    raw.advance * styled.palette[raw.style].h_scale
}

impl Setting<'_> {
    pub fn style(&self, glyph: usize) -> &Resolved {
        &self.styled.palette[self.raws[glyph].style]
    }

    /// The width there is for a line, or `None` if text does not wrap.
    pub fn room(&self, line: usize) -> Option<f32> {
        let p = &self.para;
        let first = if line == 0 { p.indent_first } else { 0.0 };
        let sides = p.indent_left + p.indent_right + first;
        self.spec.box_width.map(|w| (w.max(1.0) - sides).max(1.0))
    }

    /// The hyphen that would follow glyph `i`.
    pub fn hyphen(&self, i: usize) -> Option<&Raw> {
        let marks = &self.styled.hyphens;
        marks.get(self.raws.get(i)?.style)?.as_ref()
    }

    pub fn how(&self) -> How {
        let mut splits = Vec::new();
        if self.para.hyphenate {
            let places = hyphen::places(&self.styled.chars[self.range.clone()]);
            for at in places.into_iter().map(|p| p + self.range.start) {
                let glyph = self.raws.iter().position(|r| r.chars.start == at);
                let mark = glyph.and_then(|i| Some((i, self.hyphen(i.checked_sub(1)?)?)));
                splits.extend(mark.map(|(i, m)| (i, wide(self.styled, m))));
            }
        }
        How {
            every_line: self.para.every_line,
            justified: self.align.justified(),
            last_too: self.align == TextAlign::JustifyAll,
            splits,
        }
    }

    pub fn tall(&self, glyphs: &Range<usize>) -> Tall {
        let leading = self.spec.leading.clamp(0.5, 5.0);
        let gap = |r: &Resolved| {
            if r.leading > 0.0 {
                r.leading
            } else {
                r.nominal * leading
            }
        };
        let most = |of: &dyn Fn(&Resolved) -> f32| {
            let all = glyphs.clone().map(|i| of(self.style(i)));
            all.fold(0.0, f32::max)
        };
        // The deepest line spacing on the line counts, as in Photoshop.
        let (below, nominal) = (most(&gap), most(&|r| r.nominal));
        if nominal > 0.0 {
            return Tall { below, nominal };
        }
        let (index, palette) = (&self.styled.index, &self.styled.palette);
        let at = index.get(self.range.end).or(index.last());
        let at = at.map(|&i| &palette[i]);
        let nominal = at.map_or(self.spec.size, |r| r.nominal);
        let below = at.map_or(nominal * leading, gap);
        Tall { below, nominal }
    }

    /// How far the first baseline is below the top of the box: the height of
    /// a "d", as Illustrator's help has it for "Ascent". Photoshop's boxes in
    /// the reference files have the same.
    pub fn first_rise(&self, glyphs: &Range<usize>, nominal: f32) -> f32 {
        let own = |r: &Resolved| {
            let rise = r.face.as_ref().map_or(0.0, |f| f.face.rise());
            rise * r.nominal * r.v_scale
        };
        let most = glyphs.clone().map(|i| own(self.style(i)));
        let most = most.fold(0.0, f32::max);
        if most > 0.0 { most } else { ASCENT * nominal }
    }
}
