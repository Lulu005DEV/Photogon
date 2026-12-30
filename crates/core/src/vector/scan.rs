//! How much of each pixel an outline covers, worked out along lines across it.

use tiny_skia::{FillRule, Path, PathSegment, Point};

use crate::geom::IRect;

/// Where a pixel is looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    /// Lines per pixel.
    pub rows: i32,
    /// Points on each line, or `None` to measure how much of it is covered.
    pub points: Option<i32>,
}

/// The curves are cut into pieces this short, in pixels.
const PIECE: f32 = 1.5;

struct Lines {
    rect: IRect,
    rows: i32,
    /// Where each line is crossed, and whether that goes down or up.
    crossed: Vec<Vec<(f32, i8)>>,
}

impl Lines {
    fn edge(&mut self, a: Point, b: Point) {
        let (from, to, way) = if a.y <= b.y { (a, b, 1) } else { (b, a, -1) };
        let rows = self.rows as f32;
        let line = |y: f32| (y - self.rect.y as f32) * rows - 0.5;
        let first = line(from.y).ceil().max(0.0) as usize;
        let last = line(to.y).ceil().clamp(0.0, self.crossed.len() as f32) as usize;
        let slope = (to.x - from.x) / (to.y - from.y);
        for i in first..last {
            let y = self.rect.y as f32 + (i as f32 + 0.5) / rows;
            self.crossed[i].push((from.x + (y - from.y) * slope, way));
        }
    }

    fn path(&mut self, path: &Path) {
        let (mut start, mut at) = (Point::zero(), Point::zero());
        for segment in path.segments() {
            match segment {
                PathSegment::MoveTo(p) => {
                    self.edge(at, start);
                    (start, at) = (p, p);
                }
                PathSegment::LineTo(p) => {
                    self.edge(at, p);
                    at = p;
                }
                PathSegment::QuadTo(c, p) => {
                    let a = at;
                    self.curve(at, [c, p].iter().fold(0.0, |s, q| s + far(a, *q)), |t| {
                        let u = 1.0 - t;
                        mix([(a, u * u), (c, 2.0 * u * t), (p, t * t)])
                    });
                    at = p;
                }
                PathSegment::CubicTo(c, d, p) => {
                    let a = at;
                    let long = far(a, c) + far(c, d) + far(d, p);
                    self.curve(at, long, |t| {
                        let u = 1.0 - t;
                        let ends = [(a, u * u * u), (p, t * t * t)];
                        let hands = [(c, 3.0 * u * u * t), (d, 3.0 * u * t * t)];
                        mix([ends[0], hands[0], hands[1], ends[1]])
                    });
                    at = p;
                }
                PathSegment::Close => {
                    self.edge(at, start);
                    at = start;
                }
            }
        }
        self.edge(at, start);
    }

    fn curve(&mut self, from: Point, long: f32, at: impl Fn(f32) -> Point) {
        let pieces = (long / PIECE).ceil().clamp(4.0, 2000.0) as i32;
        let mut last = from;
        for i in 1..=pieces {
            let next = at(i as f32 / pieces as f32);
            self.edge(last, next);
            last = next;
        }
    }
}

fn far(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn mix<const N: usize>(parts: [(Point, f32); N]) -> Point {
    let sum = |of: fn(&Point) -> f32| parts.iter().map(|(p, w)| of(p) * w).sum();
    Point::from_xy(sum(|p| p.x), sum(|p| p.y))
}

/// Adds the part of a line from `a` to `b` (in pixels from the left of the
/// row) to the pixels of that row.
fn span(row: &mut [f32], (a, b): (f32, f32), points: Option<i32>) {
    let wide = row.len() as f32;
    if let Some(points) = points {
        let n = points as f32;
        let place = |x: f32| (x.clamp(0.0, wide) * n - 0.5).ceil().max(0.0) as usize;
        for i in place(a)..place(b).min(row.len() * points as usize) {
            row[i / points as usize] += 1.0 / n;
        }
        return;
    }
    // What changes from one pixel to the next, so that a long line costs no
    // more than a short one: `cover` adds it up.
    for (x, way) in [(a, 1.0), (b, -1.0)] {
        let x = x.clamp(0.0, wide);
        let i = (x as usize).min(row.len() - 1);
        let part = x - i as f32;
        row[i] += (1.0 - part) * way;
        if let Some(next) = row.get_mut(i + 1) {
            *next += part * way;
        }
    }
}

/// Covers a pixel in fine steps: near enough to how much of it is inside.
const FINE: Grid = Grid {
    rows: 16,
    points: None,
};

/// The coverage of `path` on `rect`, in 255ths: smooth as Photoshop's shapes
/// are, or with hard edges.
pub fn coverage(path: &Path, rect: IRect, rule: FillRule, smooth: bool) -> Vec<u8> {
    let hard = Grid {
        rows: 1,
        points: Some(1),
    };
    let grid = if smooth { FINE } else { hard };
    let shares = cover(path, rect, rule, grid);
    shares.iter().map(|v| (v * 255.0).round() as u8).collect()
}

/// The share of every pixel of `rect` that is inside `path`, row by row.
pub fn cover(path: &Path, rect: IRect, rule: FillRule, grid: Grid) -> Vec<f32> {
    let (w, h) = (rect.w.max(0) as usize, rect.h.max(0) as usize);
    let mut out = vec![0.0; w * h];
    if out.is_empty() {
        return out;
    }
    let mut lines = Lines {
        rect,
        rows: grid.rows,
        crossed: vec![Vec::new(); h * grid.rows as usize],
    };
    lines.path(path);
    let rows = grid.rows as usize;
    for (row, crossed) in out.chunks_mut(w).zip(lines.crossed.chunks_mut(rows)) {
        for line in crossed {
            line.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut wound, mut from) = (0i32, 0.0);
            for &(x, way) in line.iter() {
                let was = inside(wound, rule);
                wound += i32::from(way);
                match (was, inside(wound, rule)) {
                    (false, true) => from = x,
                    (true, false) => {
                        let left = rect.x as f32;
                        span(row, (from - left, x - left), grid.points);
                    }
                    _ => {}
                }
            }
        }
        if grid.points.is_none() {
            let mut sum = 0.0;
            for v in row.iter_mut() {
                sum += *v;
                *v = sum;
            }
        }
        row.iter_mut()
            .for_each(|v| *v = (*v / rows as f32).clamp(0.0, 1.0));
    }
    out
}

fn inside(wound: i32, rule: FillRule) -> bool {
    match rule {
        FillRule::Winding => wound != 0,
        FillRule::EvenOdd => wound % 2 != 0,
    }
}

#[cfg(test)]
mod tests {
    use tiny_skia::{PathBuilder, Rect};

    use super::*;

    fn square(x0: f32, y0: f32, x1: f32, y1: f32) -> Path {
        PathBuilder::from_rect(Rect::from_ltrb(x0, y0, x1, y1).unwrap())
    }

    #[test]
    fn a_square_covers_what_it_covers() {
        let area = IRect::new(0, 0, 4, 4);
        let got = cover(&square(0.5, 1.0, 2.25, 2.5), area, FillRule::Winding, FINE);
        let want = [
            0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 0.25, 0.0, 0.25, 0.5, 0.125, 0.0, 0.0, 0.0, 0.0, 0.0,
        ];
        assert!(
            got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-4),
            "{got:?}"
        );
    }

    #[test]
    fn a_circle_has_its_area_wherever_it_lies() {
        for at in [20.0, 20.3, 20.77] {
            let path = PathBuilder::from_circle(at, at, 10.0).unwrap();
            let area = IRect::new(5, 5, 32, 32);
            let sum: f32 = cover(&path, area, FillRule::Winding, FINE).iter().sum();
            assert!((sum - 314.16).abs() < 0.6, "{sum}");
        }
    }

    #[test]
    fn points_count_as_in_or_out() {
        let grid = Grid {
            rows: 4,
            points: Some(4),
        };
        let area = IRect::new(0, 0, 2, 1);
        // Up to 0.3 there is one point in four, at an eighth.
        let got = cover(&square(0.0, 0.0, 0.3, 1.0), area, FillRule::Winding, grid);
        assert_eq!(got, [0.25, 0.0]);
        let twice = {
            let mut b = PathBuilder::new();
            b.push_rect(Rect::from_ltrb(0.0, 0.0, 2.0, 1.0).unwrap());
            b.push_rect(Rect::from_ltrb(0.0, 0.0, 1.0, 1.0).unwrap());
            b.finish().unwrap()
        };
        assert_eq!(cover(&twice, area, FillRule::EvenOdd, grid), [0.0, 1.0]);
        assert_eq!(cover(&twice, area, FillRule::Winding, grid), [1.0, 1.0]);
    }
}
