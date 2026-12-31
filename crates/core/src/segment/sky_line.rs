//! Where the sky ends in each column of a picture, whatever its color: at the
//! first edge from the top. How strong that edge has to be is what leaves two
//! parts that are each as even as can be.

use super::image::Image;

/// How many strengths of edge are tried, and the weakest and the strongest.
const TRIES: usize = 48;
const FROM: f32 = 0.02;
const TO: f32 = 0.5;
/// A row is like those up to this part of the height away.
const SLOW: usize = 16;
/// How much cooler the sky is than the ground right below it.
const TURN: f32 = 0.12;
/// Grain in an even part: less does not count as more even.
const GRAIN: f64 = 1.5e-4;

/// Brightness and two differences of color.
fn parts([r, g, b]: [f32; 3]) -> [f64; 3] {
    let [r, g, b] = [r, g, b].map(f64::from);
    [(r + g + b) / 3.0, (r - b) / 2.0, (2.0 * g - r - b) / 4.0]
}

/// How uneven some pixels are, apart from changing slowly from row to row.
#[derive(Clone, Default)]
struct Rows {
    sums: Vec<(f64, [f64; 3])>,
    squares: [f64; 3],
}

impl Rows {
    fn new(h: usize) -> Self {
        Self {
            sums: vec![(0.0, [0.0; 3]); h],
            squares: [0.0; 3],
        }
    }

    fn add(&mut self, y: usize, p: [f64; 3], by: f64) {
        let row = &mut self.sums[y];
        row.0 += by;
        for ((sum, square), v) in row.1.iter_mut().zip(&mut self.squares).zip(p) {
            *sum += by * v;
            *square += by * v * v;
        }
    }

    /// The length of the shortest description, but for a constant.
    fn cost(&self) -> f64 {
        let n: f64 = self.sums.iter().map(|r| r.0).sum();
        if n < 0.5 {
            return 0.0;
        }
        // What the rows near each one look like: a sky changes slowly from
        // top to bottom, and the ground below it does not go on from there.
        let near = (self.sums.len() / SLOW).max(1);
        let around = |y: usize| {
            let rows = &self.sums[y.saturating_sub(near)..(y + near + 1).min(self.sums.len())];
            let n: f64 = rows.iter().map(|r| r.0).sum();
            [0, 1, 2].map(|c| rows.iter().map(|r| r.1[c]).sum::<f64>() / n.max(1.0))
        };
        let smooth: Vec<[f64; 3]> = (0..self.sums.len()).map(around).collect();
        let each = (0..3).map(|c| {
            let rows = self.sums.iter().zip(&smooth);
            let off = rows.map(|(r, m)| m[c] * (r.0 * m[c] - 2.0 * r.1[c]));
            (((self.squares[c] + off.sum::<f64>()) / n).max(0.0) + GRAIN).ln()
        });
        n / 2.0 * each.sum::<f64>()
    }
}

/// For each column the row that the sky ends at. `edges` are as strong as the
/// picture's own.
pub(super) fn sky_line(image: &Image, edges: &[f32]) -> Vec<usize> {
    let (w, h) = (image.w, image.h);
    let px: Vec<[f64; 3]> = image.px.iter().map(|p| parts(*p)).collect();
    let (mut sky, mut rest) = (Rows::new(h), Rows::new(h));
    (0..w * h).for_each(|i| rest.add(i / w, px[i], 1.0));
    let mut line = vec![0usize; w];
    let mut best = (f64::MAX, line.clone());
    for n in 0..TRIES {
        let weak = FROM * (TO / FROM).powf(n as f32 / (TRIES - 1) as f32);
        for x in 0..w {
            // The lines only ever go down.
            while line[x] < h && edges[line[x] * w + x] <= weak {
                let i = line[x] * w + x;
                sky.add(line[x], px[i], 1.0);
                rest.add(line[x], px[i], -1.0);
                line[x] += 1;
            }
        }
        let cost = sky.cost() + rest.cost();
        if cost < best.0 {
            best = (cost, line.clone());
        }
    }
    above_horizon(image, best.1)
}

/// Sand or a field out of focus can follow the sky without an edge. The line
/// stops where the color of the rows turns from cool to warm all at once.
fn above_horizon(image: &Image, line: Vec<usize>) -> Vec<usize> {
    let (w, h) = (image.w, image.h);
    let row = |y: usize| {
        let on = (0..w).filter(|&x| line[x] > y).map(|x| image.at(x, y));
        let (n, sum) = on.fold((0.0f32, [0.0f32; 3]), |(n, s), p| {
            (n + 1.0, [s[0] + p[0], s[1] + p[1], s[2] + p[2]])
        });
        (n * 4.0 > w as f32).then(|| sum.map(|v| v / n))
    };
    let rows: Vec<[f32; 3]> = (0..h).map_while(row).collect();
    let step = (h / 20).max(2);
    let cool = |p: [f32; 3]| p[2] - p[0].max(p[1] - 0.04);
    let turns = |y: usize| {
        let (a, b) = (cool(rows[y]), cool(rows[y + step]));
        if a > 0.0 && b < -0.04 { a - b } else { 0.0 }
    };
    let all: Vec<f32> = (0..rows.len().saturating_sub(step)).map(turns).collect();
    let most = (0..all.len()).max_by(|a, b| all[*a].total_cmp(&all[*b]));
    match most.filter(|&y| all[y] > TURN) {
        Some(y) => line.into_iter().map(|v| v.min(y + step / 2)).collect(),
        None => line,
    }
}
