//! Lays text out: cosmic-text shapes each paragraph as one line, then the
//! lines are broken, indented, justified and aligned here.

use std::ops::Range;

use cosmic_text::CacheKey;

use super::faces::{self, Choice};
use super::lines::{Item, is_wide};
use super::shaping::{hyphens, shape};
use super::style::{Resolved, Styled, resolve};
use super::{FontLibrary, optical};
use crate::doc::{TextAlign, TextSpec};

/// One glyph placed on the page. `x`, `y` is its origin on the baseline.
pub struct Glyph {
    pub key: CacheKey,
    pub x: f32,
    pub y: f32,
    pub sx: f32,
    pub sy: f32,
    pub style: usize,
    pub advance: f32,
    /// It lies on its right side, its baseline running down from `x`, `y`.
    pub lying: bool,
    /// The characters it stands for.
    pub chars: Range<usize>,
}

/// A rule drawn for underline or strikethrough.
pub struct Bar {
    pub x0: f32,
    pub x1: f32,
    pub y: f32,
    pub h: f32,
    pub style: usize,
}

pub struct Line {
    pub chars: Range<usize>,
    pub baseline: f32,
    pub top: f32,
    pub bottom: f32,
    pub x0: f32,
    pub x1: f32,
    /// Where the caret sits before each character of `chars`, then after the
    /// last one.
    pub carets: Vec<f32>,
    /// It does not fit in the paragraph box, so it is not drawn.
    pub hidden: bool,
}

/// A laid-out text. For vertical text (`vertical`) the roles of x and y
/// swap: a line is a column, its `carets` and `x0`/`x1` are positions down
/// the column, and `top`/`bottom` are its left and right edges.
#[derive(Default)]
pub struct Layout {
    pub glyphs: Vec<Glyph>,
    pub bars: Vec<Bar>,
    pub lines: Vec<Line>,
    pub palette: Vec<Resolved>,
    pub vertical: bool,
}

/// A glyph as shaped, before it is placed.
#[derive(Clone)]
pub(super) struct Raw {
    pub key: CacheKey,
    pub advance: f32,
    pub dy: f32,
    pub style: usize,
    pub chars: Range<usize>,
}

impl FontLibrary {
    /// The installed face, or one of the fallback family.
    fn pick(&self, family: &str, style: &str, bold: bool, italic: bool) -> Option<Choice> {
        faces::choose(&self.faces, family, style, bold, italic)
            .or_else(|| faces::choose(&self.faces, self.fallback.as_deref()?, "", bold, italic))
    }

    /// Positions every glyph of the text. The first baseline is at y = 0 and
    /// the text starts at x = 0 (point text is centred or right aligned
    /// about it).
    pub fn layout(&mut self, spec: &TextSpec) -> Layout {
        let mut styled = resolve(spec, &|f, s, b, i| self.pick(f, s, b, i));
        if spec.paras.iter().any(|p| p.hyphenate) {
            styled.hyphens = hyphens(&mut self.system, &styled);
        }
        let mut out = Layout::default();
        let (mut x, mut y) = (0.0, 0.0);
        let mut start = 0;
        out.vertical = spec.vertical;
        for n in 0..spec.paragraph_count() {
            let end = spec.paragraph_range(n).end;
            let mut raws = shape(&mut self.system, &styled, start..end);
            if styled.palette.iter().any(|r| r.optical) && !spec.vertical {
                optical::adjust(
                    &mut self.system,
                    &mut self.cache,
                    &mut self.profiles,
                    &styled,
                    &mut raws,
                );
            }
            if spec.vertical {
                let width = super::vertical::column(&mut out, spec, &styled, start..end, &raws, x);
                x -= width;
            } else {
                y = super::place::paragraph(&mut out, spec, &styled, (n, start..end), &raws, y);
            }
            start = end + 1;
        }
        out.palette = styled.palette;
        out
    }
}

pub(super) fn item_of(styled: &Styled, raw: &Raw, previous: Option<&Raw>, advance: f32) -> Item {
    let chars = &styled.chars[raw.chars.clone()];
    let last = chars.last().copied().unwrap_or(' ');
    let style = &styled.palette[raw.style];
    let started = previous.is_none_or(|p| p.style != raw.style);
    Item {
        space: chars.iter().all(|c| c.is_whitespace()),
        breakable: last.is_whitespace() || last == '-' || is_wide(last),
        pre: if started && previous.is_some() {
            style.kerning / 1000.0 * style.size
        } else {
            0.0
        },
        advance,
    }
}

/// Alignment used when a paragraph has no setting of its own.
pub(super) fn align_of(spec: &TextSpec, para: usize) -> TextAlign {
    spec.para_style(para).align.unwrap_or(spec.align)
}
