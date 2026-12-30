//! The average of a picture over a shape. The shape is cut into runs along
//! the rows, and sums along each row give a run in two reads, so every pixel
//! under the shape counts, however wide it is.

use rayon::prelude::*;

use super::shapes;
use super::util::luma;
use crate::filter::Image;

/// A stretch of the row `dy` below the pixel, in pixels from it.
struct Run {
    dy: i32,
    from: f32,
    to: f32,
    share: f32,
}

/// How finely a row is looked at for the shape's edges.
const LOOKS: usize = 8;

/// A pixel gathers from the opposite side, so that a bright point spreads
/// into the shape the right way up.
fn runs(shape: usize, turn: f32, radius: f32) -> Vec<Run> {
    let lines = match radius {
        r if r < 8.0 => 4,
        r if r < 24.0 => 2,
        _ => 1,
    };
    let reach = radius.ceil() as i32;
    let mut out = Vec::new();
    for dy in -reach..=reach {
        for line in 0..lines {
            let y = dy as f32 + (line as f32 + 0.5) / lines as f32 - 0.5;
            let inside = |x: f32| shapes::inside(shape, turn, -x / radius, -y / radius);
            let place = |i: usize| i as f32 / LOOKS as f32 - radius - 0.5;
            let edge = |mut a: f32, mut b: f32| {
                let first = inside(a);
                for _ in 0..8 {
                    let mid = (a + b) / 2.0;
                    if inside(mid) == first {
                        a = mid;
                    } else {
                        b = mid;
                    }
                }
                (a + b) / 2.0
            };
            let mut start = None;
            for i in 1..=((2.0 * radius + 1.0) * LOOKS as f32).ceil() as usize + 1 {
                let (a, b) = (place(i - 1), place(i));
                match (inside(b), start) {
                    (true, None) => start = Some(edge(a, b)),
                    (false, Some(from)) => {
                        out.push(Run {
                            dy,
                            from,
                            to: edge(a, b),
                            share: 1.0 / lines as f32,
                        });
                        start = None;
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// Colour times weight, and the weight.
type Sum = [f32; 5];

/// Averages the picture over the shape. Light above `threshold` counts more,
/// by up to `boost`, which makes bright spots grow into discs.
pub(super) fn average(
    image: &Image,
    shape: usize,
    turn: f32,
    radius: f32,
    (boost, threshold): (f32, f32),
) -> Vec<[f32; 4]> {
    let runs = runs(shape, turn, radius);
    let (w, h) = (image.width, image.height);
    let pad = radius.ceil() as usize + 3;
    let gain = boost * 0.5;
    let weighed = |x: isize, y: usize| -> Sum {
        let p = image.at(x, y as isize);
        let t = ((luma(p) - threshold) / (1.0 - threshold).max(1e-3)).clamp(0.0, 1.0);
        let much = 1.0 + gain * t * t * (3.0 - 2.0 * t);
        [p[0] * much, p[1] * much, p[2] * much, p[3] * much, much]
    };
    // Sums of all that is left of a place, for every row.
    let sums: Vec<Vec<Sum>> = (0..h)
        .into_par_iter()
        .map(|y| {
            let mut now = [0.0; 5];
            let mut row = Vec::with_capacity(w + 2 * pad + 1);
            row.push(now);
            for x in 0..w + 2 * pad {
                let v = weighed(x as isize - pad as isize, y);
                (0..5).for_each(|k| now[k] += v[k]);
                row.push(now);
            }
            row
        })
        .collect();
    let line = |y: usize| {
        let mut all = vec![[0.0f32; 5]; w];
        for run in &runs {
            let row = &sums[(y as i64 + i64::from(run.dy)).clamp(0, h as i64 - 1) as usize];
            let split = |at: f32| {
                let at = at + 0.5 + pad as f32;
                (at.floor() as usize, at.fract())
            };
            let ((a, fa), (b, fb)) = (split(run.from), split(run.to));
            let (left, right) = (&row[a..a + w + 1], &row[b..b + w + 1]);
            for (x, sum) in all.iter_mut().enumerate() {
                let (l, l1, r, r1) = (&left[x], &left[x + 1], &right[x], &right[x + 1]);
                for k in 0..5 {
                    let upto = r[k] + (r1[k] - r[k]) * fb;
                    sum[k] += (upto - l[k] - (l1[k] - l[k]) * fa) * run.share;
                }
            }
        }
        all.into_iter().enumerate().map(move |(x, s)| {
            if s[4] > 1e-4 {
                [0, 1, 2, 3].map(|k| (s[k] / s[4]).max(0.0))
            } else {
                image.data[y * w + x]
            }
        })
    };
    (0..h).into_par_iter().flat_map_iter(line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::IRect;

    #[test]
    fn a_dot_becomes_the_shape_and_no_light_is_lost() {
        let n = 41;
        let mut data = vec![[0.0, 0.0, 0.0, 1.0]; n * n];
        data[20 * n + 20] = [1.0; 4];
        let image = Image {
            rect: IRect::new(0, 0, n as i32, n as i32),
            width: n,
            height: n,
            open: false,
            data,
        };
        // A triangle that points up: wide below, narrow above.
        let out = average(&image, 1, 0.0, 12.0, (0.0, 1.0));
        let row = |y: usize| (0..n).filter(|x| out[y * n + x][0] > 1e-4).count();
        assert!(
            row(25) > row(13) + 6,
            "{} below, {} above",
            row(25),
            row(13)
        );
        let total: f32 = out.iter().map(|p| p[0]).sum();
        assert!((total - 1.0).abs() < 0.02, "{total}");
        // Even all over a disc.
        let disc = average(&image, 0, 0.0, 10.0, (0.0, 1.0));
        let (middle, side) = (disc[20 * n + 20][0], disc[20 * n + 27][0]);
        assert!((middle - side).abs() < 1e-4);
    }
}
