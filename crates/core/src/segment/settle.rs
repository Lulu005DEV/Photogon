//! Pixels next to each other that look the same belong together. This lets
//! what is judged pixel by pixel come to rest that way.

use rayon::prelude::*;

/// How often every pixel looks around itself.
const ROUNDS: usize = 12;
/// How much the neighbors count beside a pixel's own color.
const TOGETHER: f32 = 1.5;
/// How different two neighbors may be to count as one thing, squared.
const SAME: f32 = 0.003;

/// The neighbors that are looked at: close by, and a little farther.
const AROUND: [(isize, isize, f32); 12] = [
    (-1, 0, 1.0),
    (1, 0, 1.0),
    (0, -1, 1.0),
    (0, 1, 1.0),
    (-1, -1, 0.7),
    (1, -1, 0.7),
    (-1, 1, 0.7),
    (1, 1, 0.7),
    (-3, 0, 0.5),
    (3, 0, 0.5),
    (0, -3, 0.5),
    (0, 3, 0.5),
];

/// `judged` (0 to 1) after the pixels in `open` have listened to the ones
/// around them. The others stay as they are.
pub(super) fn settled(
    px: &[[f32; 3]],
    (w, h): (usize, usize),
    judged: Vec<f32>,
    open: impl Fn(usize) -> bool + Sync,
) -> Vec<f32> {
    let open: Vec<usize> = (0..judged.len()).filter(|&i| open(i)).collect();
    let mut now = judged.clone();
    // How strongly each neighbor counts does not change from round to round.
    let ties: Vec<[(u32, f32); 12]> = open
        .par_iter()
        .map(|&i| {
            let (x, y) = ((i % w) as isize, (i / w) as isize);
            AROUND.map(|(dx, dy, near)| {
                let (u, v) = (x + dx, y + dy);
                if u < 0 || v < 0 || u >= w as isize || v >= h as isize {
                    return (i as u32, 0.0);
                }
                let n = v as usize * w + u as usize;
                let off: f32 = (0..3).map(|c| (px[i][c] - px[n][c]).powi(2)).sum();
                (n as u32, near / (1.0 + off / SAME))
            })
        })
        .collect();
    for _ in 0..ROUNDS {
        let next: Vec<f32> = (open.par_iter().zip(&ties))
            .map(|(&i, ties)| {
                let pull: f32 = ties.iter().map(|(n, t)| t * (now[*n as usize] - 0.5)).sum();
                let own = (judged[i] - 0.5) * 8.0;
                1.0 / (1.0 + (-(own + pull * TOGETHER)).exp())
            })
            .collect();
        for (&i, v) in open.iter().zip(next) {
            now[i] = v;
        }
    }
    now
}
