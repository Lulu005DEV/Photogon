//! Colour tables for Indexed mode.

use std::collections::HashMap;

/// How a table is chosen when converting to Indexed mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteKind {
    /// The colours the picture uses most (median cut).
    Adaptive,
    /// An even grid through the RGB cube.
    Uniform,
    /// The 216 web-safe colours.
    Web,
}

impl PaletteKind {
    pub const ALL: [Self; 3] = [Self::Adaptive, Self::Uniform, Self::Web];

    pub fn label(self) -> &'static str {
        match self {
            Self::Adaptive => "Adaptive",
            Self::Uniform => "Uniform",
            Self::Web => "Web (216 colors)",
        }
    }
}

/// Up to 256 colours.
#[derive(Clone, Debug)]
pub struct Palette {
    colors: Vec<[u8; 3]>,
    /// Nearest colour for each 5-bit-per-channel cell, for dithering.
    cells: Vec<u8>,
}

impl PartialEq for Palette {
    fn eq(&self, other: &Self) -> bool {
        self.colors == other.colors
    }
}

fn distance(a: [u8; 3], b: [u8; 3]) -> i32 {
    // Weighted towards green, which the eye separates best.
    let d = |i: usize| i32::from(a[i]) - i32::from(b[i]);
    2 * d(0) * d(0) + 4 * d(1) * d(1) + 3 * d(2) * d(2)
}

impl Palette {
    /// A table of `colors` (at most 256; an empty list becomes black).
    pub fn new(mut colors: Vec<[u8; 3]>) -> Self {
        colors.truncate(256);
        if colors.is_empty() {
            colors.push([0, 0, 0]);
        }
        let mut palette = Self {
            colors,
            cells: Vec::new(),
        };
        palette.cells = (0..32768usize)
            .map(|cell| {
                let level = |shift: usize| (((cell >> shift) & 31) as u8) << 3 | 4;
                palette.nearest([level(10), level(5), level(0)]) as u8
            })
            .collect();
        palette
    }

    pub fn colors(&self) -> &[[u8; 3]] {
        &self.colors
    }

    pub fn len(&self) -> usize {
        self.colors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
    }

    /// Index of the closest colour, searched exactly.
    pub fn nearest(&self, color: [u8; 3]) -> usize {
        let mut best = (i32::MAX, 0);
        for (i, &c) in self.colors.iter().enumerate() {
            best = best.min((distance(color, c), i));
        }
        best.1
    }

    /// Index of the closest colour from a table of 32,768 cells. Quick, and
    /// off by a few levels; the dither's error diffusion absorbs that.
    pub fn nearest_quick(&self, color: [u8; 3]) -> usize {
        let cell = |i: usize| usize::from(color[i] >> 3);
        usize::from(self.cells[cell(0) << 10 | cell(1) << 5 | cell(2)])
    }

    /// Moves 0..1 colours to their closest table colours, remembering the
    /// answer for colours it has already seen.
    pub fn snap(&self, pixels: &mut [[f32; 4]]) {
        let mut seen: HashMap<[u8; 3], [u8; 3]> = HashMap::new();
        for p in pixels {
            let key = [0, 1, 2].map(|i| (p[i].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            let found = *seen
                .entry(key)
                .or_insert_with(|| self.colors[self.nearest(key)]);
            for i in 0..3 {
                p[i] = f32::from(found[i]) / 255.0;
            }
        }
    }

    pub fn web() -> Self {
        let levels = [0u8, 51, 102, 153, 204, 255];
        Self::new(grid(&levels))
    }

    pub fn uniform(count: usize) -> Self {
        let per_side = (1..=6)
            .rev()
            .find(|n| n * n * n <= count)
            .unwrap_or(2)
            .max(2);
        let levels: Vec<u8> = (0..per_side)
            .map(|i| (i * 255 / (per_side - 1)) as u8)
            .collect();
        Self::new(grid(&levels))
    }

    /// The `count` colours (at most 256) that best stand for `pixels`, by
    /// median cut on a 5-bit histogram. Transparent pixels are ignored.
    pub fn adaptive(pixels: &[[f32; 4]], count: usize) -> Self {
        let mut bins: HashMap<u16, (u64, [u64; 3])> = HashMap::new();
        for p in pixels.iter().filter(|p| p[3] > 0.5) {
            let c = [0, 1, 2].map(|i| (p[i].clamp(0.0, 1.0) * 255.0 + 0.5) as u64);
            let key = ((c[0] >> 3) << 10 | (c[1] >> 3) << 5 | (c[2] >> 3)) as u16;
            let bin = bins.entry(key).or_default();
            bin.0 += 1;
            for (sum, v) in bin.1.iter_mut().zip(c) {
                *sum += v;
            }
        }
        let colours: Vec<Bin> = bins.into_values().map(Bin::from).collect();
        Self::new(median_cut(colours, count.clamp(2, 256)))
    }
}

fn grid(levels: &[u8]) -> Vec<[u8; 3]> {
    let mut out = Vec::new();
    for &r in levels {
        for &g in levels {
            for &b in levels {
                out.push([r, g, b]);
            }
        }
    }
    out
}

/// A group of similar colours: how many pixels, and their average.
#[derive(Clone, Copy)]
struct Bin {
    count: u64,
    mean: [f32; 3],
}

impl From<(u64, [u64; 3])> for Bin {
    fn from((count, sum): (u64, [u64; 3])) -> Self {
        Self {
            count,
            mean: sum.map(|s| s as f32 / count as f32),
        }
    }
}

fn median_cut(all: Vec<Bin>, target: usize) -> Vec<[u8; 3]> {
    let mut boxes = vec![all];
    while boxes.len() < target {
        let widest = boxes
            .iter()
            .enumerate()
            .filter(|(_, b)| b.len() > 1)
            .map(|(i, b)| {
                (
                    spread(b).1 * b.iter().map(|c| c.count).sum::<u64>() as f32,
                    i,
                )
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, index)) = widest else {
            break;
        };
        let mut group = boxes.swap_remove(index);
        let (channel, _) = spread(&group);
        group.sort_by(|a, b| a.mean[channel].total_cmp(&b.mean[channel]));
        let half = group.iter().map(|c| c.count).sum::<u64>() / 2;
        let mut seen = 0;
        let cut = group
            .iter()
            .position(|c| {
                seen += c.count;
                seen >= half
            })
            .unwrap_or(0)
            .clamp(0, group.len() - 2)
            + 1;
        let upper = group.split_off(cut);
        boxes.push(group);
        boxes.push(upper);
    }
    boxes
        .iter()
        .map(|group| {
            let total: u64 = group.iter().map(|c| c.count).sum();
            [0, 1, 2].map(|i| {
                let sum: f32 = group.iter().map(|c| c.mean[i] * c.count as f32).sum();
                (sum / total.max(1) as f32 + 0.5) as u8
            })
        })
        .collect()
}

/// The channel with the widest range in a group, and that range.
fn spread(group: &[Bin]) -> (usize, f32) {
    (0..3)
        .map(|i| {
            let lo = group.iter().map(|c| c.mean[i]).fold(f32::MAX, f32::min);
            let hi = group.iter().map(|c| c.mean[i]).fold(f32::MIN, f32::max);
            (i, hi - lo)
        })
        .fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a })
}
