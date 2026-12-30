//! The rim between chosen pixels and the others. Along it a pixel can hold a
//! little of both sides, and here it is worked out how much of each.

/// How a pixel is mixed from the color on one side and that on the other.
pub(crate) struct Mix {
    /// How much of it is the front, 0 to 1.
    pub share: f32,
    /// How far the pixel is from any mix of the two, squared.
    pub off: f32,
    /// How far the two are from each other, squared.
    pub apart: f32,
}

pub(crate) fn mix<const N: usize>(px: &[f32; N], front: &[f32; N], back: &[f32; N]) -> Mix {
    let (mut apart, mut along) = (0.0, 0.0);
    for c in 0..N {
        let d = front[c] - back[c];
        apart += d * d;
        along += (px[c] - back[c]) * d;
    }
    let share = (along / apart.max(1e-9)).clamp(0.0, 1.0);
    let one = |c: usize| px[c] - back[c] - (front[c] - back[c]) * share;
    Mix {
        share,
        off: (0..N).map(|c| one(c).powi(2)).sum(),
        apart,
    }
}

impl Mix {
    /// The two sides look alike, so the pixel says nothing.
    pub fn is_faint(&self) -> bool {
        self.apart < 0.004
    }

    /// The pixel is something else, not a mix of these two.
    pub fn is_other(&self) -> bool {
        self.off > (0.06 * self.apart).max(0.004)
    }
}

/// How many steps each pixel is from the rim, on its own side of it: 1 next
/// to the other side, 2 behind that, and 0 for all that is farther than `far`.
pub(crate) fn depths(on: &[bool], (w, h): (usize, usize), far: u8) -> Vec<u8> {
    let mut depth = vec![0u8; on.len()];
    let mut front: Vec<usize> = (0..on.len())
        .filter(|&i| beside(i, w, h).any(|n| on[n] != on[i]))
        .collect();
    front.iter().for_each(|&i| depth[i] = 1);
    for step in 2..=far {
        let mut next = Vec::new();
        for i in front {
            for n in beside(i, w, h) {
                if depth[n] == 0 && on[n] == on[i] {
                    depth[n] = step;
                    next.push(n);
                }
            }
        }
        front = next;
    }
    depth
}

/// The pixels left, right, above and below.
pub(crate) fn beside(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    let sides = [
        (x > 0).then(|| i - 1),
        (x + 1 < w).then_some(i + 1),
        (y > 0).then(|| i - w),
        (y + 1 < h).then_some(i + w),
    ];
    sides.into_iter().flatten()
}

/// The mean of the colors around `i` on the front and on the back, the nearest
/// counting most. `weigh` says for a pixel which side it is on and how well it
/// stands for that side.
pub(crate) fn both_sides<const N: usize>(
    px: impl Fn(usize) -> [f32; N],
    weigh: impl Fn(usize) -> (bool, f32),
    (w, h): (usize, usize),
    i: usize,
    reach: usize,
) -> Option<([f32; N], [f32; N])> {
    let (x, y) = (i % w, i / w);
    let (mut sum, mut all) = ([[0.0f32; N]; 2], [0.0f32; 2]);
    for v in y.saturating_sub(reach)..(y + reach + 1).min(h) {
        for u in x.saturating_sub(reach)..(x + reach + 1).min(w) {
            let j = v * w + u;
            let (front, weight) = weigh(j);
            if weight <= 0.0 {
                continue;
            }
            let away = (u.abs_diff(x).pow(2) + v.abs_diff(y).pow(2)) as f32;
            let (side, weight) = (usize::from(front), weight / (1.0 + away));
            let from = px(j);
            (0..N).for_each(|c| sum[side][c] += from[c] * weight);
            all[side] += weight;
        }
    }
    let mean = |side: usize| sum[side].map(|v| v / all[side]);
    (all[0] > 0.0 && all[1] > 0.0).then(|| (mean(1), mean(0)))
}
