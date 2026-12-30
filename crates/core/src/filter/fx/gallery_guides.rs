//! Lines the Blur Gallery dialog draws on the picture to show the shape of
//! the effect (canvas pixels).

use super::Fx;
use super::kinds::FxKind;
use crate::geom::IRect;

fn ellipse(centre: (f32, f32), rx: f32, ry: f32, angle: f32) -> Vec<(f32, f32)> {
    let (s, c) = angle.to_radians().sin_cos();
    (0..=64)
        .map(|k| {
            let a = k as f32 / 64.0 * std::f32::consts::TAU;
            let (u, t) = (a.cos() * rx, a.sin() * ry);
            (centre.0 + u * c - t * s, centre.1 + u * s + t * c)
        })
        .collect()
}

fn line(centre: (f32, f32), angle: f32, across: f32, length: f32) -> Vec<(f32, f32)> {
    let (s, c) = angle.to_radians().sin_cos();
    let mid = (centre.0 - s * across, centre.1 + c * across);
    vec![
        (mid.0 - c * length, mid.1 - s * length),
        (mid.0 + c * length, mid.1 + s * length),
    ]
}

/// The outline of the effect: ellipses, bands or a path.
pub fn guides(fx: &Fx, f: IRect) -> Vec<Vec<(f32, f32)>> {
    let v = &fx.values;
    let w = f.w as f32;
    let at = |x: f32, y: f32| {
        (
            f.x as f32 + x / 100.0 * f.w as f32,
            f.y as f32 + y / 100.0 * f.h as f32,
        )
    };
    let centre = at(v[0], v[1]);
    match fx.kind {
        FxKind::IrisBlur => {
            let (rx, ry) = (v[2] / 100.0 * w, v[3] / 100.0 * w);
            let wide = 1.0 + v[5] / 100.0;
            vec![
                ellipse(centre, rx, ry, v[4]),
                ellipse(centre, rx * wide, ry * wide, v[4]),
            ]
        }
        FxKind::TiltShiftBlur => {
            let (band, outer) = (v[3] / 100.0 * w, (v[3] + v[4]) / 100.0 * w);
            let long = f.w.max(f.h) as f32 * 2.0;
            [band, -band, outer, -outer]
                .map(|d| line(centre, v[2], d, long))
                .to_vec()
        }
        FxKind::SpinBlur => {
            let (r, outer) = (v[2] / 100.0 * w, (v[2] + v[3]) / 100.0 * w);
            vec![
                ellipse(centre, r, r, 0.0),
                ellipse(centre, outer, outer, 0.0),
            ]
        }
        FxKind::PathBlur => vec![vec![at(v[0], v[1]), at(v[2], v[3])]],
        _ => Vec::new(),
    }
}
