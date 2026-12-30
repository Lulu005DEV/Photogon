//! Placing one shaped paragraph: breaking it into lines, then indenting,
//! justifying and aligning each.

use std::ops::Range;

use super::bars::bars;
use super::compose::{Cut, lines};
use super::layout::{Glyph, Layout, Line, Raw, align_of, item_of};
use super::lines::{cumulative, ink_end};
use super::setting::{ASCENT, Setting, Tall, wide};
use super::style::Styled;
use crate::doc::{TextAlign, TextSpec};

/// Fraction of the size below the baseline that a line occupies.
const DESCENT: f32 = 0.25;

/// Lays out paragraph `n` (characters `range`); `y` is the baseline of the
/// line before it. Returns the baseline of its last line.
pub(super) fn paragraph(
    out: &mut Layout,
    spec: &TextSpec,
    styled: &Styled,
    (n, range): (usize, Range<usize>),
    raws: &[Raw],
    mut y: f32,
) -> f32 {
    let items: Vec<_> = raws
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let before = i.checked_sub(1).map(|j| &raws[j]);
            item_of(styled, r, before, wide(styled, r))
        })
        .collect();
    let set = Setting {
        spec,
        styled,
        raws,
        cum: cumulative(&items),
        items,
        para: spec.para_style(n),
        align: align_of(spec, n),
        n,
        range,
    };
    let cuts = lines(&set.items, &set.cum, &set.how(), |line| set.room(line));
    let count = cuts.len();
    for (k, cut) in cuts.into_iter().enumerate() {
        y = set.line(out, (k, count), &cut, y);
    }
    y
}

impl Setting<'_> {
    /// Adds line `k` of `count`; `y` is the baseline before it. Returns its
    /// own.
    fn line(&self, out: &mut Layout, (k, count): (usize, usize), cut: &Cut, y: f32) -> f32 {
        let (a, b) = (cut.glyphs.start, cut.glyphs.end);
        let Tall { below, nominal } = self.tall(&cut.glyphs);
        let y = match self.spec.text_box() {
            Some([top, _]) if out.lines.is_empty() => top + self.first_rise(&cut.glyphs, nominal),
            _ if out.lines.is_empty() => y,
            _ if k == 0 => {
                let before = self.spec.para_style(self.n.saturating_sub(1));
                y + below + before.space_after + self.para.space_before
            }
            _ => y + below,
        };
        let end = ink_end(&self.items, &cut.glyphs);
        let mark = b.checked_sub(1).filter(|_| cut.hyphen);
        let mark = mark.and_then(|i| self.hyphen(i));
        let tail = mark.map_or(0.0, |m| wide(self.styled, m));
        let ink = self.cum[end] - self.cum[a] + tail;
        let first = if k == 0 { self.para.indent_first } else { 0.0 };
        let lead = self.para.indent_left + first;
        let boxed = self.spec.box_width.is_some();
        let avail = self.room(k).unwrap_or(0.0);

        let gaps = (a..end).filter(|&i| self.items[i].space).count();
        let last = k + 1 == count && self.align != TextAlign::JustifyAll;
        let flush = boxed && self.align.justified() && !last;
        // The letters of a word alone on its line are spread out.
        let letters = (end - a + usize::from(mark.is_some())).saturating_sub(1);
        let extra = match (flush, gaps) {
            (false, _) => 0.0,
            (true, 0) => ((avail - ink) / letters.max(1) as f32).max(0.0),
            (true, _) => (avail - ink) / gaps as f32,
        };
        let after = |i: usize| match (self.items[i].space, gaps) {
            _ if i >= end || i + 1 == end && mark.is_none() => 0.0,
            (_, 0) | (true, _) => extra,
            _ => 0.0,
        };
        let side = if extra == 0.0 { self.align.side() } else { 0 };
        let x0 = match (boxed, side) {
            (true, 0) | (false, 0) => lead,
            (true, 1) => lead + (avail - ink) / 2.0,
            (true, _) => lead + avail - ink,
            (false, 1) => -ink / 2.0,
            (false, _) => -ink,
        };
        let (from, bar) = (out.glyphs.len(), out.bars.len());
        let mut moved = 0.0;
        let mut put = |r: &Raw, x: f32, advance: f32, chars: Range<usize>| {
            let st = &self.styled.palette[r.style];
            out.glyphs.push(Glyph {
                key: r.key,
                x,
                y: y - st.baseline + r.dy,
                sx: st.h_scale,
                sy: st.v_scale,
                style: r.style,
                advance,
                lying: false,
                chars,
            });
        };
        for i in a..b {
            let (r, item) = (&self.raws[i], &self.items[i]);
            let x = x0 + self.cum[i] + item.pre - self.cum[a] + moved;
            put(r, x, item.advance + after(i), r.chars.clone());
            moved += after(i);
        }
        if let Some(m) = mark {
            let at = self.raws[b - 1].chars.end;
            put(m, x0 + ink - tail + moved, tail, at..at);
        }
        let (chars, carets) = self.carets(&out.glyphs[from..], k + 1 == count, x0);
        let inked = from + (end - a) + usize::from(mark.is_some());
        bars(out, self.styled, from..inked, y);
        // A line whose baseline is under the box is kept, but not drawn.
        let hidden = self
            .spec
            .text_box()
            .is_some_and(|[_, bottom]| y > bottom + 0.5)
            || out.lines.last().is_some_and(|l| l.hidden);
        if hidden {
            out.glyphs.truncate(from);
            out.bars.truncate(bar);
        }
        out.lines.push(Line {
            chars,
            baseline: y,
            top: y - ASCENT * nominal,
            bottom: y + DESCENT * nominal,
            x0,
            x1: x0 + ink + moved,
            carets,
            hidden,
        });
        y
    }

    /// The characters of a line, and where the caret stands before each of
    /// them and after the last.
    fn carets(&self, placed: &[Glyph], last: bool, x0: f32) -> (Range<usize>, Vec<f32>) {
        let from = placed.first().map_or(self.range.start, |g| g.chars.start);
        let to = if last {
            self.range.end
        } else {
            placed.last().map_or(from, |g| g.chars.end)
        };
        let tail = placed.last().map_or(x0, |g| g.x + g.advance);
        let mut carets = vec![tail; to.saturating_sub(from) + 1];
        for g in placed {
            let m = g.chars.len().max(1) as f32;
            for (t, c) in g.chars.clone().enumerate() {
                if let Some(slot) = carets.get_mut(c - from) {
                    *slot = g.x + g.advance * t as f32 / m;
                }
            }
        }
        (from..to, carets)
    }
}
