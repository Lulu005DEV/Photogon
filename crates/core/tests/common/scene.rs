//! A made-up scene and pictures of it, for lining up and blending.

use photogon_core::Document;

/// A made-up scene with plenty of corners: boxes and discs of many sizes.
pub fn scene(x: f32, y: f32) -> [f32; 3] {
    let hash = |n: i32, m: i32| {
        let mut v = (n as u32).wrapping_mul(0x9E37_79B9) ^ (m as u32).wrapping_mul(0x85EB_CA6B);
        v = (v ^ (v >> 15)).wrapping_mul(2_246_822_519);
        v = (v ^ (v >> 13)).wrapping_mul(3_266_489_917);
        (v ^ (v >> 16)) as f32 / u32::MAX as f32
    };
    let mut c = [
        0.45 + 0.2 * (x / 300.0).sin(),
        0.5 + 0.15 * (y / 200.0).cos(),
        0.5,
    ];
    for (size, strong) in [(97.0, 0.5), (53.0, 0.6), (31.0, 0.5)] {
        let (i, j) = ((x / size).floor(), (y / size).floor());
        let salt = size as i32 * 1000;
        let h = |k: i32| hash(i as i32 + salt * k, j as i32);
        let (u, v) = (x / size - i, y / size - j);
        let (cx, cy, r) = (0.3 + 0.4 * h(1), 0.3 + 0.4 * h(2), 0.12 + 0.2 * h(3));
        let inside = if h(4) > 0.5 {
            (u - cx).abs() < r && (v - cy).abs() < r * 0.7
        } else {
            (u - cx).hypot(v - cy) < r
        };
        if inside && h(5) > 0.35 {
            for (k, c) in c.iter_mut().enumerate() {
                *c += (h(6 + k as i32) - *c) * strong;
            }
        }
    }
    c
}

/// A view of the scene: `at` gives the place in the scene for each pixel.
pub fn view(w: u32, h: u32, light: f32, at: impl Fn(f32, f32) -> (f32, f32)) -> Document {
    let mut doc = Document::new(w, h, Some([255; 4]));
    let px: Vec<[f32; 4]> = (0..w * h)
        .map(|i| {
            let (mut sum, base) = ([0.0; 3], ((i % w) as f32, (i / w) as f32));
            // Four samples a pixel, for soft edges.
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let (x, y) = at(base.0 + dx, base.1 + dy);
                let c = scene(x, y);
                (0..3).for_each(|k| sum[k] += c[k] / 4.0);
            }
            [sum[0] * light, sum[1] * light, sum[2] * light, 1.0]
        })
        .collect();
    let canvas = doc.canvas();
    doc.active_layer_mut().unwrap().write_canvas(canvas, &px);
    doc
}
