//! Brush effects that rework the pixels they pass over: blur, sharpen,
//! dodge, burn and sponge. The formulas are Photogon's own.

use serde::{Deserialize, Serialize};

use crate::blend::BlendMode;
use crate::depth::Px;
use crate::geom::IRect;

/// Which tones Dodge and Burn act on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tonal {
    Shadows,
    #[default]
    Midtones,
    Highlights,
}

impl Tonal {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Shadows, "Shadows"),
        (Self::Midtones, "Midtones"),
        (Self::Highlights, "Highlights"),
    ];

    /// How strongly a pixel of lightness `l` (0 to 1) counts as this tone.
    fn weight(self, l: f32) -> f32 {
        match self {
            Self::Shadows => (1.0 - l) * (1.0 - l),
            Self::Midtones => 4.0 * l * (1.0 - l),
            Self::Highlights => l * l,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    Blur,
    Sharpen,
    Dodge(Tonal),
    Burn(Tonal),
    /// Raises (`true`) or lowers colour saturation.
    Sponge(bool),
}

fn lightness(p: Px) -> f32 {
    0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]
}

/// How to read the pixels of a rectangle.
type Read<'a> = &'a dyn Fn(IRect) -> Vec<Px>;

impl Effect {
    /// The pixels of `rect` with the effect at full strength. The stroke
    /// mixes this with the original by its coverage. `edge` is the canvas:
    /// blurs repeat its border pixels instead of fading into the empty space
    /// beyond it. `gentle` holds the effect back (see `StrokeKit::gentle`).
    /// Whether it does the same to every number of a pixel.
    pub(super) fn is_even(self) -> bool {
        matches!(self, Self::Blur | Self::Sharpen)
    }

    pub(super) fn run(
        self,
        read: Read,
        rect: IRect,
        edge: IRect,
        brush_size: f32,
        gentle: bool,
    ) -> Vec<Px> {
        let radius = (1.0 + brush_size * 0.03).round().clamp(1.0, 8.0) as i32;
        match self {
            Self::Blur => blurred(read, rect, edge, radius),
            Self::Sharpen => {
                let soft = blurred(read, rect, edge, radius);
                let mut out = read(rect);
                for (p, s) in out.iter_mut().zip(&soft) {
                    for k in 0..3 {
                        p[k] = (p[k] + 2.0 * (p[k] - s[k])).clamp(0.0, 1.0);
                    }
                }
                if gentle {
                    hold_back(&mut out, read, rect, edge);
                }
                out
            }
            _ => {
                let mut out = read(rect);
                out.iter_mut().for_each(|p| *p = self.pixel(*p, gentle));
                out
            }
        }
    }

    /// The tone and colour effects, which look at one pixel only.
    fn pixel(self, p: Px, gentle: bool) -> Px {
        if p[3] <= 0.0 {
            return p;
        }
        let l = lightness(p);
        let map = |f: &dyn Fn(f32) -> f32| [f(p[0]), f(p[1]), f(p[2]), p[3]];
        match self {
            // Protect Tones moves only the lightness, less and less near
            // black and white, so nothing clips and hues stay as they are.
            Self::Dodge(t) if gentle => {
                let k = 0.7 * t.weight(l) * (1.0 - l.powi(4));
                relit(p, l + (1.0 - l) * k)
            }
            Self::Burn(t) if gentle => {
                let k = 0.7 * t.weight(l) * (1.0 - (1.0 - l).powi(4));
                relit(p, l * (1.0 - k))
            }
            Self::Dodge(t) => {
                let k = 0.7 * t.weight(l);
                map(&|c| c + (1.0 - c) * k)
            }
            Self::Burn(t) => {
                let k = 0.7 * t.weight(l);
                map(&|c| c * (1.0 - k))
            }
            Self::Sponge(more) => {
                // Vibrance: colours that are already strong change least.
                let share = if gentle { 1.0 - chroma(p) } else { 1.0 };
                let by = if more { 1.0 + share } else { 1.0 - share };
                map(&|c| (l + (c - l) * by).clamp(0.0, 1.0))
            }
            Self::Blur | Self::Sharpen => p,
        }
    }
}

/// How strong a colour is, 0 for a grey to 1.
fn chroma(p: Px) -> f32 {
    let high = p[0].max(p[1]).max(p[2]);
    let low = p[0].min(p[1]).min(p[2]);
    if high <= 0.0 {
        0.0
    } else {
        (high - low) / high
    }
}

/// The colour of `p` at another lightness.
fn relit(p: Px, l: f32) -> Px {
    let grey = [l, l, l, 1.0];
    let c = crate::blend::over([p[0], p[1], p[2], 1.0], grey, BlendMode::Luminosity);
    [c[0], c[1], c[2], p[3]]
}

/// Protect Detail: a sharpened pixel may go only a little past the darkest
/// and lightest of its neighbours, so edges get no halo and grain no specks.
fn hold_back(out: &mut [Px], read: Read, rect: IRect, edge: IRect) {
    const PAST: f32 = 0.04;
    let around = rect.inflate(1).intersect(edge);
    if around.is_empty() {
        return;
    }
    let seen = read(around);
    let at = |x: i32, y: i32| {
        let x = x.clamp(around.x, around.right() - 1) - around.x;
        let y = y.clamp(around.y, around.bottom() - 1) - around.y;
        seen[(y * around.w + x) as usize]
    };
    for (i, p) in out.iter_mut().enumerate() {
        let (x, y) = (rect.x + i as i32 % rect.w, rect.y + i as i32 / rect.w);
        for (k, v) in p.iter_mut().take(3).enumerate() {
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                let near = at(x + dx, y + dy)[k];
                (low, high) = (low.min(near), high.max(near));
            }
            *v = v.clamp((low - PAST).max(0.0), (high + PAST).min(1.0));
        }
    }
}

/// A box blur of `rect`, averaging with premultiplied alpha so that the
/// colour of see-through pixels does not bleed in.
fn blurred(read: Read, rect: IRect, edge: IRect, r: i32) -> Vec<Px> {
    let padded = rect.inflate(r);
    let (w, h) = (padded.w as usize, padded.h as usize);
    let inner = padded.intersect(edge);
    if inner.is_empty() {
        return read(rect);
    }
    let seen = read(inner);
    let mut data: Vec<Px> = Vec::with_capacity(w * h);
    for y in padded.y..padded.y + padded.h {
        for x in padded.x..padded.x + padded.w {
            let (cx, cy) = (
                (x.clamp(inner.x, inner.x + inner.w - 1) - inner.x) as usize,
                (y.clamp(inner.y, inner.y + inner.h - 1) - inner.y) as usize,
            );
            let p = seen[cy * inner.w as usize + cx];
            data.push([p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]]);
        }
    }
    for horizontal in [true, false] {
        data = pass(&data, (w, h), r as usize, horizontal);
    }
    let mut out = Vec::with_capacity(rect.area());
    for y in 0..rect.h as usize {
        for x in 0..rect.w as usize {
            let p = data[(y + r as usize) * w + x + r as usize];
            out.push(if p[3] > 1e-6 {
                [p[0] / p[3], p[1] / p[3], p[2] / p[3], p[3]]
            } else {
                [0.0; 4]
            });
        }
    }
    out
}

/// One running-sum pass of the box blur, along rows or along columns.
fn pass(src: &[Px], (w, h): (usize, usize), r: usize, horizontal: bool) -> Vec<Px> {
    let (len, lines) = if horizontal { (w, h) } else { (h, w) };
    let at = |line: usize, i: usize| {
        if horizontal {
            line * w + i
        } else {
            i * w + line
        }
    };
    let mut out = vec![[0.0; 4]; w * h];
    for line in 0..lines {
        let mut acc = [0.0f32; 4];
        let mut added = 0;
        for i in 0..len {
            let hi = (i + r).min(len - 1);
            while added <= hi {
                (0..4).for_each(|k| acc[k] += src[at(line, added)][k]);
                added += 1;
            }
            if i > r {
                (0..4).for_each(|k| acc[k] -= src[at(line, i - r - 1)][k]);
            }
            let n = (hi - i.saturating_sub(r) + 1) as f32;
            out[at(line, i)] = acc.map(|v| v / n);
        }
    }
    out
}
