//! Places on a small map: boxes, sides, middles and what is enclosed.

use crate::Map;

/// Places of a map: left, top, right and bottom, all inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rect(pub [usize; 4]);

impl Rect {
    pub fn of(r: [f32; 4], (w, h): (f32, f32), m: &Map) -> Self {
        let on = |v: f32, all: f32, n: usize| ((v / all * n as f32).max(0.0) as usize).min(n - 1);
        Self([
            on(r[0], w, m.w),
            on(r[1], h, m.h),
            on(r[2] - 0.5, w, m.w),
            on(r[3] - 0.5, h, m.h),
        ])
    }

    pub fn round(cells: &[usize], w: usize) -> Self {
        let mut r = [usize::MAX, usize::MAX, 0, 0];
        for &i in cells {
            let (x, y) = (i % w, i / w);
            r = [r[0].min(x), r[1].min(y), r[2].max(x), r[3].max(y)];
        }
        Self(r)
    }

    pub fn area(self) -> f32 {
        let [l, t, r, b] = self.0;
        ((r + 1).saturating_sub(l) * (b + 1).saturating_sub(t)) as f32
    }

    /// What two rectangles share of what they cover together.
    pub fn like(self, o: Self) -> f32 {
        let (a, b) = (self.0, o.0);
        let both = Self([
            a[0].max(b[0]),
            a[1].max(b[1]),
            a[2].min(b[2]),
            a[3].min(b[3]),
        ]);
        let both = both.area();
        both / (self.area() + o.area() - both).max(1.0)
    }

    pub fn holds(self, x: usize, y: usize) -> bool {
        let [l, t, r, b] = self.0;
        (l..=r).contains(&x) && (t..=b).contains(&y)
    }

    pub fn size(self) -> (usize, usize) {
        let [l, t, r, b] = self.0;
        (r - l + 1, b - t + 1)
    }

    /// In pixels of a picture of this size, with `more` places around it.
    pub fn pixels(self, m: &Map, (w, h): (f32, f32), more: f32) -> [f32; 4] {
        let [l, t, r, b] = self.0.map(|v| v as f32);
        let (sx, sy) = (w / m.w as f32, h / m.h as f32);
        [
            ((l - more) * sx).max(0.0),
            ((t - more) * sy).max(0.0),
            ((r + 1.0 + more) * sx).min(w),
            ((b + 1.0 + more) * sy).min(h),
        ]
    }
}

pub(super) fn cells(m: &Map) -> impl Iterator<Item = usize> + '_ {
    let on = m.data.iter().enumerate().filter(|(_, v)| **v > 0.5);
    on.map(|(i, _)| i)
}

/// The share of the box's sides that an answer comes up to, or nearly.
pub(super) fn along(on: impl Iterator<Item = usize>, w: usize, r: Rect) -> f32 {
    let ([l, t, right, b], (rw, rh)) = (r.0, r.size());
    let (dx, dy) = (1 + rw / 40, 1 + rh / 40);
    let (mut rows, mut columns) = (vec![[false; 2]; rh], vec![[false; 2]; rw]);
    for (x, y) in on.map(|i| (i % w, i / w)).filter(|&(x, y)| r.holds(x, y)) {
        rows[y - t][0] |= x < l + dx;
        rows[y - t][1] |= x + dx > right;
        columns[x - l][0] |= y < t + dy;
        columns[x - l][1] |= y + dy > b;
    }
    let met = rows.iter().chain(&columns).flatten().filter(|v| **v);
    met.count() as f32 / (2 * (rw + rh)) as f32
}

/// The place of a piece that is farthest from its edge, roughly: the one that
/// is left when the piece is worn away from all sides.
pub(super) fn middle(piece: &[usize], w: usize, h: usize) -> usize {
    let mut on = vec![false; w * h];
    piece.iter().for_each(|&i| on[i] = true);
    let mut left = piece.to_vec();
    loop {
        let inner = |&&i: &&usize| {
            let x = i % w;
            let around = [i.wrapping_sub(1), i + 1, i.wrapping_sub(w), i + w];
            x > 0 && x + 1 < w && around.iter().all(|&j| on.get(j).is_some_and(|v| *v))
        };
        let next: Vec<usize> = left.iter().filter(inner).copied().collect();
        if next.is_empty() {
            return left[left.len() / 2];
        }
        left.iter().for_each(|&i| on[i] = false);
        next.iter().for_each(|&i| on[i] = true);
        left = next;
    }
}

/// The places that an answer goes all the way round.
pub(super) fn enclosed(m: &Map) -> Vec<usize> {
    let (w, h) = (m.w, m.h);
    let side = |i: &usize| i.is_multiple_of(w) || i % w == w - 1 || i / w == 0 || i / w == h - 1;
    let mut open: Vec<bool> = m.data.iter().map(|v| *v > 0.5).collect();
    let mut stack: Vec<usize> = (0..w * h).filter(side).filter(|i| !open[*i]).collect();
    stack.iter().for_each(|&i| open[i] = true);
    while let Some(i) = stack.pop() {
        for j in beside(i, w, h) {
            if !open[j] {
                open[j] = true;
                stack.push(j);
            }
        }
    }
    (0..w * h).filter(|i| !open[*i]).collect()
}

/// The places left, right, above and below.
pub(super) fn beside(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let x = i % w;
    let near = [
        (x > 0).then(|| i - 1),
        (x + 1 < w).then_some(i + 1),
        i.checked_sub(w),
        Some(i + w).filter(|j| *j < w * h),
    ];
    near.into_iter().flatten()
}
