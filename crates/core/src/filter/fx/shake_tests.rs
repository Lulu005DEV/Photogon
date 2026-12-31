//! Shake Reduction on a made-up picture.

use super::MAX_PARAMS;
use super::shake::{along, trace, unshake};
use super::shake_find::find;
use crate::filter::Image;
use crate::geom::IRect;

/// A picture of 420 × 420, and the same blurred along a line.
fn shaken(length: f32, angle: f32) -> (Image, Image) {
    const N: usize = 420;
    // Boxes of many sizes, so that nothing repeats at an even distance.
    let mix = |n: usize| {
        let mut v = (n as u32 + 1).wrapping_mul(2_654_435_761);
        v = (v ^ (v >> 15)).wrapping_mul(2_246_822_519);
        v = (v ^ (v >> 13)).wrapping_mul(3_266_489_917);
        ((v ^ (v >> 16)) % 1009) as usize
    };
    let mut plane = vec![0.4f32; N * N];
    for n in 0..500 {
        let (x, y) = (mix(n * 5 + 1) % N, mix(n * 5 + 2) % N);
        let (w, h) = (4 + mix(n * 5 + 3) % 60, 4 + mix(n * 5 + 4) % 60);
        let v = 0.05 + 0.9 * mix(n * 5 + 5) as f32 / 1009.0;
        for j in y..(y + h).min(N) {
            plane[j * N + x..j * N + (x + w).min(N)].fill(v);
        }
    }
    let data: Vec<[f32; 4]> = plane.iter().map(|&v| [v, v, v, 1.0]).collect();
    let image = |data| Image {
        rect: IRect::new(0, 0, N as i32, N as i32),
        width: N,
        height: N,
        open: false,
        data,
    };
    let soft = along(&plane, N, N, &trace(length, angle));
    let soft = soft.into_iter().map(|v| [v, v, v, 1.0]).collect();
    (image(data), image(soft))
}

#[test]
fn the_shake_is_found_and_taken_out() {
    for (length, angle) in [(16.0, 0.0), (22.0, 30.0), (18.0, -60.0)] {
        let (sharp, soft) = shaken(length, angle);
        let (l, a) = find(&soft).expect("a shake");
        let off = (a - angle).rem_euclid(180.0);
        assert!((l - length).abs() < 3.0, "{l} for {length}");
        assert!(off.min(180.0 - off) < 8.0, "{a} for {angle}");
        let mut v = [0.0; MAX_PARAMS];
        v[..5].copy_from_slice(&[1.0, 0.0, 0.0, 0.0, 30.0]);
        let out = unshake(&soft, &trace(l, a), &v);
        let error = |px: &[[f32; 4]]| -> f32 {
            let far = |i: &usize| (80..340).contains(&(i % 420)) && (80..340).contains(&(i / 420));
            (0..px.len())
                .filter(far)
                .map(|i| (px[i][0] - sharp.data[i][0]).powi(2))
                .sum()
        };
        let (before, after) = (error(&soft.data), error(&out));
        assert!(
            after < before * 0.6,
            "{length} {angle}: {before} to {after}"
        );
    }
}

#[test]
fn a_sharp_picture_is_left_alone() {
    let (sharp, _) = shaken(10.0, 0.0);
    assert!(find(&sharp).is_none(), "{:?}", find(&sharp));
}

#[test]
fn a_picture_that_was_enlarged_is_no_shaken_one() {
    let (sharp, _) = shaken(10.0, 0.0);
    // Five times as large, with straight lines between its pixels.
    let n = 420usize;
    let at = |x: usize, y: usize| sharp.data[y * n + x][0];
    let read = |i: usize| {
        let (x, y) = ((i % n) as f32 / 5.0, (i / n) as f32 / 5.0);
        let (u, v) = (x as usize, y as usize);
        let (fx, fy) = (x.fract(), y.fract());
        let row = |v: usize| at(u, v) + (at(u + 1, v) - at(u, v)) * fx;
        let l = row(v) + (row(v + 1) - row(v)) * fy;
        [l, l, l, 1.0]
    };
    let large = Image {
        data: (0..n * n).map(read).collect(),
        ..sharp
    };
    assert!(find(&large).is_none(), "{:?}", find(&large));
}
