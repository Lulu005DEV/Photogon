//! The fifteen warp shapes, for text and for pictures.
//!
//! Each is one Bezier patch over a box. Where its sixteen points go was
//! measured on Photoshop by the PhotoCraft project (see `NOTICE.md`), and
//! agrees with the five warped texts by Photoshop 2026 in the reference files.

use std::f64::consts::PI;

use kurbo::{Point, Rect};

use crate::doc::{TextWarp, WarpStyle};

type Spot = [f64; 2];
/// The points of a patch, row by row, in parts of the box.
type Patch = [[Spot; 4]; 4];

fn flat() -> Patch {
    std::array::from_fn(|j| std::array::from_fn(|i| [i as f64 / 3.0, j as f64 / 3.0]))
}

fn between(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// The level edge of the box at height `y` as a part of a circle, on the same
/// two ends. A positive `rise` lifts its middle. `tall` is the box's height
/// over its width: the circle is one on the picture.
fn bowed(y: f64, rise: f64, tall: f64) -> [Spot; 4] {
    if rise.abs() < 1e-9 {
        return std::array::from_fn(|i| [i as f64 / 3.0, y]);
    }
    let half = rise.abs() * PI / 2.0;
    let reach = 2.0 / 3.0 * (half / 2.0).tan() / half.sin();
    let (along, up) = (reach * half.cos(), reach * half.sin() / tall);
    let y1 = y - up * rise.signum();
    [[0.0, y], [along, y1], [1.0 - along, y1], [1.0, y]]
}

/// The whole box round one centre. The edge on the inner side keeps its ends,
/// and the box keeps its height.
fn round(bend: f64, tall: f64) -> Patch {
    if bend.abs() < 1e-9 {
        return flat();
    }
    let half = bend.abs() * PI / 2.0;
    let inner = 0.5 / half.sin();
    let reach = 4.0 / 3.0 * (half / 2.0).tan();
    let (sin, cos) = half.sin_cos();
    std::array::from_fn(|j| {
        let v = j as f64 / 3.0;
        // Worked out as if it bent upwards, and turned over if it does not.
        let out = if bend > 0.0 { 1.0 - v } else { v };
        let r = inner + tall * out;
        let x = [
            -r * sin,
            -r * sin + reach * r * cos,
            r * sin - reach * r * cos,
            r * sin,
        ];
        let up = [r * cos, r * cos + reach * r * sin];
        std::array::from_fn(|i| {
            let up = (up[usize::from(i == 1 || i == 2)] - inner * cos) / tall;
            let y = if bend > 0.0 { 1.0 - up } else { up };
            [0.5 + x[i], y]
        })
    })
}

/// Rows from `top` to `bottom`.
fn rows(top: [Spot; 4], bottom: [Spot; 4]) -> Patch {
    std::array::from_fn(|j| {
        let t = j as f64 / 3.0;
        std::array::from_fn(|i| [0, 1].map(|k| between(top[i][k], bottom[i][k], t)))
    })
}

/// Moves the four inner points: left top, right top, left bottom, right
/// bottom.
fn inner(p: &mut Patch, by: [Spot; 4]) {
    for ((j, i), by) in [(1, 1), (1, 2), (2, 1), (2, 2)].into_iter().zip(by) {
        p[j][i] = [p[j][i][0] + by[0], p[j][i][1] + by[1]];
    }
}

fn shape(style: WarpStyle, b: f64, tall: f64) -> Patch {
    let mut p = flat();
    let (top, bottom) = (p[0], p[3]);
    match style {
        WarpStyle::Arc => p = round(b, tall),
        WarpStyle::Arch => p = std::array::from_fn(|j| bowed(j as f64 / 3.0, b, tall)),
        WarpStyle::Bulge => p = rows(bowed(0.0, b, tall), bowed(1.0, -b, tall)),
        WarpStyle::ArcLower => p = rows(top, bowed(1.0, -b, tall)),
        WarpStyle::ArcUpper => p = rows(bowed(0.0, b, tall), bottom),
        WarpStyle::ShellLower => {
            let arc = round(-b, tall);
            (p[3], p[2][0], p[2][3]) = (arc[3], arc[2][0], arc[2][3]);
        }
        WarpStyle::ShellUpper => {
            let arc = round(b, tall);
            (p[0], p[1][0], p[1][3]) = (arc[0], arc[1][0], arc[1][3]);
        }
        WarpStyle::Flag => {
            for row in &mut p {
                row[1][1] -= 2.0 * b;
                row[2][1] += 2.0 * b;
            }
        }
        WarpStyle::Wave => {
            let w = 4.0 / 3.0 * b;
            inner(&mut p, [[0.0, w], [0.0, -w], [0.0, w], [0.0, -w]]);
        }
        WarpStyle::Fish => {
            for (j, row) in p.iter_mut().enumerate() {
                let much = 2.0 * b * (2.0 * j as f64 / 3.0 - 1.0);
                row[1][1] += much;
                row[2][1] -= much;
            }
        }
        WarpStyle::Rise => {
            for row in &mut p {
                row[0][1] += 2.0 * b;
                row[1][1] += 2.0 * b;
            }
        }
        WarpStyle::FishEye => {
            let f = 2.0 / 3.0 * b;
            inner(&mut p, [[-f, -f], [f, -f], [-f, f], [f, f]]);
        }
        WarpStyle::Inflate | WarpStyle::Squeeze => {
            let (out, side) = (b / 3.0, if style == WarpStyle::Inflate { b } else { -b });
            for i in [1, 2] {
                p[0][i][1] -= out;
                p[3][i][1] += out;
                p[i][0][0] -= side / 3.0;
                p[i][3][0] += side / 3.0;
            }
            let (x, y) = (side / 9.0, b / 9.0);
            inner(&mut p, [[-x, -y], [x, -y], [-x, y], [x, y]]);
        }
        WarpStyle::Twist if b >= 0.0 => {
            inner(&mut p, [[b, 0.0], [0.0, b], [0.0, -b], [-b, 0.0]]);
        }
        WarpStyle::Twist => inner(&mut p, [[0.0, -b], [b, 0.0], [-b, 0.0], [0.0, b]]),
    }
    p
}

/// The points scaled about the middle between the first and the last.
fn scaled(line: [Spot; 4], by: f64) -> [Spot; 4] {
    let middle = [0, 1].map(|k| (line[0][k] + line[3][k]) / 2.0);
    line.map(|p| [0, 1].map(|k| between(middle[k], p[k], by)))
}

/// Rows and columns trade places, and so do x and y.
fn turned(p: &Patch) -> Patch {
    std::array::from_fn(|j| std::array::from_fn(|i| [p[i][j][1], p[i][j][0]]))
}

/// Rows and columns trade places.
fn columns(p: &Patch) -> Patch {
    std::array::from_fn(|j| std::array::from_fn(|i| p[i][j]))
}

/// A warp over a box.
pub struct Bend {
    patch: Patch,
    area: Rect,
}

impl Bend {
    /// `None` if the box has no width or height.
    pub fn new(w: &TextWarp, area: Rect) -> Option<Self> {
        if area.width() <= 0.0 || area.height() <= 0.0 {
            return None;
        }
        let part = |v: f32| f64::from(v).clamp(-1.0, 1.0);
        let tall = area.height() / area.width();
        let (tall, across, down) = if w.vertical {
            (1.0 / tall, part(w.v_distort), part(w.h_distort))
        } else {
            (tall, part(w.h_distort), part(w.v_distort))
        };
        let mut patch = shape(w.style, part(w.bend), tall);
        if down != 0.0 {
            // The outer rows grow or shrink; the others follow what they do.
            let (top, bottom) = (scaled(patch[0], 1.0 - down), scaled(patch[3], 1.0 + down));
            let (a, b) = (patch[0], patch[3]);
            for (j, row) in patch.iter_mut().enumerate() {
                let t = j as f64 / 3.0;
                for (i, p) in row.iter_mut().enumerate() {
                    for k in [0, 1] {
                        p[k] += between(top[i][k] - a[i][k], bottom[i][k] - b[i][k], t);
                    }
                }
            }
        }
        if across != 0.0 {
            let mut lines = columns(&patch);
            for (i, line) in lines.iter_mut().enumerate() {
                *line = scaled(*line, 1.0 + across * (2.0 * i as f64 / 3.0 - 1.0));
            }
            patch = columns(&lines);
        }
        if w.vertical {
            patch = turned(&patch);
        }
        Some(Self { patch, area })
    }

    /// Where a point goes.
    pub fn at(&self, p: Point) -> Point {
        let weights = |t: f64| {
            let s = 1.0 - t;
            [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]
        };
        let (area, mut out) = (self.area, [0.0; 2]);
        let u = weights((p.x - area.x0) / area.width());
        let v = weights((p.y - area.y0) / area.height());
        for (row, v) in self.patch.iter().zip(v) {
            for (spot, u) in row.iter().zip(u) {
                out = [out[0] + u * v * spot[0], out[1] + u * v * spot[1]];
            }
        }
        Point::new(
            area.x0 + out[0] * area.width(),
            area.y0 + out[1] * area.height(),
        )
    }
}
