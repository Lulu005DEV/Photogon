//! The colors that are surely in an object, and those that are surely around
//! it. They are kept apart and not averaged: a balloon with red and white
//! stripes is red and white, and nowhere pink.

/// How much farther a color counts that is seen elsewhere in the object only.
const ELSEWHERE: f32 = 0.004;
/// The same for one around it. What is cut off by an object is seldom just a
/// few pixels wide, so it would be seen close by as well.
const FAR_AROUND: f32 = 0.05;
/// How far a color that is known nowhere is from the object. An outline or a
/// rim is like that, and rather belongs to the object.
const UNKNOWN: f32 = 0.05;
/// What it costs to count on a pixel right at the rough edge, around the
/// object and in it. The model loses a rim more often than it adds one.
const UNSURE: [f32; 2] = [0.08, 0.04];
/// What it costs to count on a spot at the end of the reach.
const AWAY: f32 = 0.0225;
/// Colors nearer to each other than this can hardly be told apart, squared.
const ALIKE: f32 = 0.002;
/// Steps of a color channel that count as one in the lists.
const LEVELS: usize = 12;

type Rgb = [f32; 3];

fn between(a: &Rgb, b: &Rgb) -> f32 {
    (0..3).map(|c| (a[c] - b[c]).powi(2)).sum()
}

/// What was seen on one side.
struct Side {
    /// The mean color in every cell of a grid, and what it costs to count on
    /// it: nothing where it is sure, and the more, the nearer the edge is.
    cells: Vec<Option<(Rgb, f32)>>,
    /// The colors that make up most of it, from all of the picture.
    all: Vec<Rgb>,
}

pub(super) struct Known {
    step: usize,
    w: usize,
    h: usize,
    reach: usize,
    /// Around the object, and in it.
    sides: [Side; 2],
}

impl Known {
    /// `depth` is how far each pixel is from the rough edge, up to `band`,
    /// and 0 beyond that.
    pub fn of(px: &[Rgb], w: usize, on: &[bool], depth: &[u8], band: u8) -> Self {
        let step = usize::from(band / 4).max(1);
        let (cw, ch) = (w.div_ceil(step), (px.len() / w).div_ceil(step));
        let sure = |i: usize| match depth[i] {
            0 => 1.0,
            d => f32::from(d) / f32::from(band + 1),
        };
        let side = |kind: bool| {
            let mut cells = vec![([0.0f32; 3], 0.0f32, 0.0f32); cw * ch];
            let mut bins = vec![([0.0f32; 3], 0.0f32); LEVELS.pow(3)];
            for (i, p) in px.iter().enumerate().filter(|(i, _)| on[*i] == kind) {
                let cell = &mut cells[i / w / step * cw + i % w / step];
                let sure = sure(i);
                (0..3).for_each(|c| cell.0[c] += p[c] * sure);
                (cell.1, cell.2) = (cell.1 + sure, cell.2 + 1.0);
                if sure > 0.7 {
                    let level = |v: f32| ((v * LEVELS as f32) as usize).min(LEVELS - 1);
                    let bin = p.iter().fold(0, |n, v| n * LEVELS + level(*v));
                    (0..3).for_each(|c| bins[bin].0[c] += p[c]);
                    bins[bin].1 += 1.0;
                }
            }
            let least = (bins.iter().map(|b| b.1).sum::<f32>() * 0.002).max(8.0);
            let unsure = UNSURE[usize::from(kind)];
            let cell = |(sum, sure, n): (Rgb, f32, f32)| {
                (n > 0.0).then(|| (sum.map(|v| v / sure), unsure * (1.0 - sure / n)))
            };
            let kept = bins.into_iter().filter(|b| b.1 > least);
            Side {
                cells: cells.into_iter().map(cell).collect(),
                all: kept.map(|(sum, n)| sum.map(|v| v / n)).collect(),
            }
        };
        Self {
            step,
            w: cw,
            h: ch,
            reach: usize::from(band) * 3 / step + 1,
            sides: [side(false), side(true)],
        }
    }

    /// How far a color is from the nearest one known on a side.
    fn off(&self, side: usize, px: &Rgb, (x, y): (usize, usize)) -> f32 {
        let extra = [FAR_AROUND, ELSEWHERE][side];
        let side = &self.sides[side];
        let (x, y, r) = (x / self.step, y / self.step, self.reach);
        let far = side.all.iter().map(|c| between(c, px) + extra);
        let mut least = far.fold(f32::MAX, f32::min);
        let away = |a: usize, b: usize| AWAY * (a.abs_diff(b).pow(2) as f32) / (r * r) as f32;
        for v in y.saturating_sub(r)..(y + r + 1).min(self.h) {
            let down = away(v, y);
            if down >= least {
                continue;
            }
            for u in x.saturating_sub(r)..(x + r + 1).min(self.w) {
                if let Some((color, cost)) = &side.cells[v * self.w + u] {
                    // Most spots cost too much whatever their color is.
                    let cost = cost + down + away(u, x);
                    if cost < least {
                        least = least.min(cost + between(color, px));
                    }
                }
            }
        }
        least
    }

    /// What the color of a pixel says: 0 for around the object, and 1 for the
    /// object. Nothing if nothing is known.
    pub fn tell(&self, px: &Rgb, at: (usize, usize)) -> Option<f32> {
        let [back, own] = [0, 1].map(|s| self.off(s, px, at));
        let own = own.min(UNKNOWN);
        (back < f32::MAX).then(|| (back + ALIKE) / (back + own + ALIKE * 2.0))
    }
}
