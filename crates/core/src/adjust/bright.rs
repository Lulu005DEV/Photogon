//! Brightness/Contrast, the current way and the way before CS3 ("Use
//! Legacy").
//!
//! The current way keeps black and white where they are. Brightness
//! multiplies, and eases off before white; darkening is the way back.
//! Contrast then pulls the two halves apart along two parabolas. Both shapes
//! were measured from pictures in the tests of the psd-tools project (MIT).

/// Slider ranges of the current way and the legacy one.
pub const BRIGHTNESS: i32 = 150;
pub const CONTRAST: (i32, i32) = (-50, 100);
pub const LEGACY: i32 = 100;

/// Middle gray, which legacy contrast turns around.
const PIVOT: f32 = 127.0 / 255.0;

pub(super) fn legacy(brightness: i32, contrast: i32) -> impl Fn(f32) -> f32 {
    let line = line(brightness, contrast);
    move |v| line(v).clamp(0.0, 1.0)
}

/// A straight line: shifted, and turned around middle gray.
pub(crate) fn line(brightness: i32, contrast: i32) -> impl Fn(f32) -> f32 {
    let shift = brightness as f32 / 255.0;
    let c = (contrast as f32 / 100.0).clamp(-1.0, 1.0);
    move |v| {
        if c > 0.0 {
            (v + shift - PIVOT) / (1.0 - c).max(1e-4) + PIVOT
        } else {
            (v - PIVOT) * (1.0 + c) + PIVOT + shift
        }
    }
}

/// The brightness that doubles.
const DOUBLE: f32 = 110.0;
/// Where the plain factor ends and the easing begins.
const KNEE: f32 = 132.55;
/// How far full contrast pulls the middle of each half.
const PULL: f32 = 24.35;

/// Points of the curve that brightens by the factor `s`: a line up to the
/// knee, and from there a Bezier curve that runs into white.
fn brighter(s: f32) -> Vec<(f32, f32)> {
    const STEPS: usize = 800;
    // How far this is from doing nothing.
    let w = 1.0 - 1.0 / s;
    let lead = 266.56 - 149.98 * w + 204.24 * w * w;
    let run = 43.82 - 261.64 * w + 635.67 * w * w;
    let (first, second) = ((lead / s, lead), (255.0 - run, 255.0 - run * s.powf(-4.02)));
    let ends = ((KNEE / s, KNEE), (255.0, 255.0));
    let mut out = vec![(0.0, 0.0)];
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let u = 1.0 - t;
        let share = [u * u * u, 3.0 * t * u * u, 3.0 * t * t * u, t * t * t];
        let at = |f: fn((f32, f32)) -> f32| {
            let all = [ends.0, first, second, ends.1].map(f);
            all.iter().zip(share).map(|(p, w)| p * w).sum::<f32>()
        };
        let before = out[out.len() - 1];
        out.push((
            at(|p| p.0).max(before.0),
            at(|p| p.1).clamp(before.1, 255.0),
        ));
    }
    out
}

/// Where a line of points that only goes right is at `v`.
fn along(points: &[(f32, f32)], v: f32) -> f32 {
    let i = points.partition_point(|p| p.0 <= v);
    let i = i.clamp(1, points.len() - 1);
    let (a, b) = (points[i - 1], points[i]);
    let part = ((v - a.0) / (b.0 - a.0).max(1e-9)).clamp(0.0, 1.0);
    a.1 + (b.1 - a.1) * part
}

/// How far contrast moves `v`: down in the dark half, up in the bright one.
fn pulled(v: f32) -> f32 {
    let t = v / 127.5;
    if t < 1.0 {
        -4.0 * t * (1.0 - t)
    } else {
        4.0 * (t - 1.0) * (2.0 - t)
    }
}

pub(super) fn modern(brightness: i32, contrast: i32) -> impl Fn(f32) -> f32 {
    let b = brightness.clamp(-BRIGHTNESS, BRIGHTNESS) as f32;
    let c = contrast.clamp(CONTRAST.0, CONTRAST.1) as f32 / 100.0 * PULL;
    let mut points = brighter((b.abs() / DOUBLE).exp2());
    if b < 0.0 {
        points.iter_mut().for_each(|p| *p = (p.1, p.0));
    }
    move |v| {
        let v = v.clamp(0.0, 1.0) * 255.0;
        let lit = if b == 0.0 { v } else { along(&points, v) };
        ((lit + c * pulled(lit)) / 255.0).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_set_changes_nothing() {
        for v in [0.0, 0.2, 0.5, 0.77, 1.0] {
            assert!((modern(0, 0)(v) - v).abs() < 1e-3, "{v}");
            assert!((legacy(0, 0)(v) - v).abs() < 1e-6, "{v}");
        }
    }

    #[test]
    fn brightness_keeps_black_and_white_but_the_legacy_kind_does_not() {
        let up = modern(100, 0);
        assert!(up(0.0) < 0.01 && up(1.0) > 0.99);
        assert!(up(0.5) > 0.6, "{}", up(0.5));
        let down = modern(-100, 0);
        assert!(down(0.5) < 0.4 && down(1.0) > 0.99);
        assert!(legacy(100, 0)(0.0) > 0.3);
    }

    /// Values of a file made with Photoshop, before and after.
    #[test]
    fn it_does_what_was_measured() {
        type Case = (i32, i32, &'static [(u8, u8)]);
        let measured: [Case; 4] = [
            (150, -21, &[(13, 37), (52, 133), (91, 204), (143, 243)]),
            (23, 70, &[(57, 49), (101, 112), (156, 195), (211, 241)]),
            (-31, 47, &[(42, 26), (97, 69), (152, 125), (231, 218)]),
            (-95, -50, &[(33, 24), (88, 60), (143, 90), (239, 167)]),
        ];
        for (b, c, pairs) in measured {
            let f = modern(b, c);
            for (from, to) in pairs {
                let got = f(f32::from(*from) / 255.0) * 255.0;
                let near = (got - f32::from(*to)).abs() <= 1.0;
                assert!(near, "{b} {c}: {from} gives {got}, not {to}");
            }
        }
    }

    #[test]
    fn more_brightness_is_always_brighter() {
        let mut before = [0.0; 52];
        for b in -150..=150 {
            let f = modern(b, 0);
            let now: [f32; 52] = std::array::from_fn(|i| f(i as f32 / 51.0));
            assert!(now.windows(2).all(|w| w[1] >= w[0]), "{b} goes down");
            assert!(now.iter().zip(before).all(|(n, o)| *n >= o - 1e-4), "{b}");
            before = now;
        }
    }

    #[test]
    fn contrast_darkens_shadows_and_lifts_highlights() {
        let f = modern(0, 100);
        assert!((f(63.0 / 255.0) * 255.0 - 38.6).abs() < 1.0);
        assert!((f(191.0 / 255.0) * 255.0 - 215.4).abs() < 1.0);
        // Legacy contrast at 100 leaves only black and white.
        assert_eq!((legacy(0, 100)(0.4), legacy(0, 100)(0.6)), (0.0, 1.0));
    }
}
