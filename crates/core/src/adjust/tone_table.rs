//! Levels, and what working in whole numbers does to tables.
//!
//! In an 8-bit picture each step of Levels ends in one of 256 values. The
//! gamma does not follow its power down to black, where that would rise
//! without end: it starts as a line and runs into the power a little above.
//! Both were measured from pictures in the tests of the psd-tools project
//! (MIT).

use super::LevelsChannel;
use super::lut::{STEPS, Table};

fn nearest(v: f32) -> f32 {
    (v + 0.5).floor()
}

/// A table of a rule on 0 to 255. With `eight` it goes from whole numbers to
/// whole numbers.
pub(super) fn table(eight: bool, f: impl Fn(f32) -> f32) -> Table {
    std::array::from_fn(|i| {
        let v = i as f32 / STEPS as f32 * 255.0;
        let to = if eight { nearest(f(nearest(v))) } else { f(v) };
        (to / 255.0).clamp(0.0, 1.0)
    })
}

/// The power `1 / gamma` on 0 to 255, with its start near black.
fn power(gamma: f32) -> impl Fn(f32) -> f32 {
    let ideal = move |v: f32| 255.0 * (v / 255.0).powf(1.0 / gamma);
    let end = (8.0 + 49.5 * (1.0 - 1.0 / gamma)).min(31.0);
    let top = ideal(end);
    let start = (2.36 * gamma - 0.79).min(ideal(1.0)).min(3.0 * top / end);
    let slope = top / end / gamma;
    move |v| {
        if gamma <= 1.0 || v >= end {
            return ideal(v);
        }
        let u = v / end;
        let back = 1.0 - u;
        u * back * back * end * start + u * u * (3.0 - 2.0 * u) * top - u * u * back * end * slope
    }
}

pub(super) fn levels(channel: LevelsChannel, eight: bool) -> Table {
    let number = |v: u8| f32::from(v);
    let (black, low) = (number(channel.black), number(channel.out_black));
    let span = (number(channel.white) - black).max(1.0);
    let range = number(channel.out_white) - low;
    let gamma = channel.gamma.clamp(0.1, 10.0);
    let bent = power(gamma);
    let whole = move |v: f32| if eight { nearest(v) } else { v };
    table(eight, move |v| {
        let t = whole(((v - black) * 255.0 / span).clamp(0.0, 255.0));
        let y = if gamma == 1.0 { t } else { whole(bent(t)) };
        low + range * y / 255.0
    })
}

/// Posterize in an 8-bit picture: 256 values shared out evenly, and the
/// levels cut to whole numbers.
pub(super) fn posterized(levels: u8, v: f32) -> f32 {
    let n = f32::from(levels.max(2));
    let band = (nearest(v * 255.0) * n / 256.0).floor();
    (band * 255.0 / (n - 1.0)).floor().clamp(0.0, 255.0) / 255.0
}

#[cfg(test)]
mod tests {
    use super::super::lut::lookup;
    use super::*;

    /// Values of files made with Photoshop, before and after.
    #[test]
    fn levels_do_what_was_measured() {
        type Case = ([u8; 4], f32, &'static [(u8, u8)]);
        let measured: [Case; 4] = [
            (
                [39, 217, 25, 255],
                1.52,
                &[(40, 28), (44, 42), (55, 72), (69, 96)],
            ),
            (
                [70, 197, 0, 196],
                2.05,
                &[(71, 6), (75, 29), (80, 53), (90, 79)],
            ),
            (
                [44, 214, 0, 255],
                1.78,
                &[(47, 17), (51, 35), (60, 66), (74, 96)],
            ),
            (
                [33, 255, 0, 255],
                0.7,
                &[(37, 1), (43, 3), (52, 8), (63, 14)],
            ),
        ];
        for ([black, white, out_black, out_white], gamma, pairs) in measured {
            let set = LevelsChannel {
                black,
                white,
                gamma,
                out_black,
                out_white,
            };
            let t = levels(set, true);
            for (from, to) in pairs {
                let got = lookup(&t, f32::from(*from) / 255.0) * 255.0;
                let near = (got - f32::from(*to)).abs() <= 1.01;
                assert!(near, "{gamma}: {from} gives {got}, not {to}");
            }
        }
    }

    #[test]
    fn the_start_of_a_gamma_is_smooth() {
        for gamma in [1.05, 1.2, 1.5, 2.0, 3.0, 6.0, 9.99] {
            let f = power(gamma);
            let all: Vec<f32> = (0..=2550).map(|i| f(i as f32 / 10.0)).collect();
            assert_eq!(all[0], 0.0);
            let up = all.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] < 2.5);
            assert!(up, "{gamma}");
        }
    }

    #[test]
    fn posterize_shares_out_all_256_values() {
        let of = |v: u8| (posterized(3, f32::from(v) / 255.0) * 255.0).round();
        assert_eq!([85, 86, 170, 171].map(of), [0.0, 127.0, 127.0, 255.0]);
    }
}
