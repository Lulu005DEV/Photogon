//! Special Effects: spatter, plants, stars and weather.

use std::f32::consts::{PI, TAU};

use super::sheet::{Sheet, ease, rough};
use super::{Entry, brush, picture};
use crate::paint::parts::{ColourDynamics, Dynamics, Scatter};
use crate::paint::rng::Rng;
use crate::paint::{BrushImages, BrushSettings};

/// Drops of many sizes, thickest in the middle.
fn drops(count: u32, largest: f32, seed: u32) -> BrushImages {
    let mut sheet = Sheet::blank();
    let mut rng = Rng::new(seed);
    for _ in 0..count {
        let (turn, r) = (rng.unit() * TAU, rng.unit().powf(0.8) * 0.88);
        let size = largest * (0.15 + 0.85 * rng.unit().powi(3)) * (1.2 - r);
        sheet.dot(r * turn.cos(), r * turn.sin(), size, 0.25, 1.0);
    }
    picture(sheet)
}

fn sponge() -> BrushImages {
    picture(Sheet::from(|x, y| {
        let r = x.hypot(y) + (rough(x * 3.0, y * 3.0, 4) - 0.5) * 0.5;
        let holes = rough(x * 8.0 + 2.0, y * 8.0, 12);
        ease(0.92, 0.7, r) * ease(0.44, 0.54, holes)
    }))
}

fn grass() -> BrushImages {
    let mut sheet = Sheet::blank();
    let mut rng = Rng::new(3);
    for i in 0..7 {
        let lean = (i as f32 - 3.0) / 3.0;
        let foot = (lean * 0.12, 0.92);
        let top = (
            lean * 0.62 + 0.1 * rng.signed(),
            -0.9 + 0.75 * rng.unit() * lean.abs(),
        );
        sheet.blade(foot, top, -0.16 * lean, 0.055, 1.0);
    }
    picture(sheet)
}

/// A pointed leaf with lighter veins and a short stem.
fn leaf() -> BrushImages {
    let mut stem = Sheet::blank();
    stem.blade((-0.55, 0.0), (-0.97, 0.1), 0.05, 0.03, 1.0);
    picture(stem.each(|x, y, stem| {
        let t = (x + 0.62) / 1.55;
        if !(0.0..=1.0).contains(&t) {
            return stem;
        }
        let half = 0.5 * (PI * t.powf(0.75)).sin().max(0.0).powf(0.85);
        let body = ease(half, half - 0.02, y.abs());
        let middle = ease(0.03, 0.012, y.abs());
        let side = ((t - y.abs() * 0.9) * 7.0).fract();
        let vein = ease(0.09, 0.03, side.min(1.0 - side)) * ease(0.02, 0.1, y.abs());
        (body * (1.0 - 0.75 * middle.max(0.7 * vein))).max(stem)
    }))
}

/// A star of five straight-sided points.
fn star() -> BrushImages {
    picture(Sheet::from(|x, y| {
        let (r, turn) = (x.hypot(y), (x.atan2(-y) + TAU) % (TAU / 5.0));
        // Distance to the straight side between a point and the next notch.
        let half = TAU / 10.0;
        let turn = turn.min(TAU / 5.0 - turn);
        let (tip, notch) = (0.94, 0.38);
        let (nx, ny) = (notch * half.cos(), notch * half.sin());
        let (px, py) = (r * turn.cos(), r * turn.sin());
        let side = (nx - tip) * py - ny * (px - tip);
        ease(-0.004, 0.004, side)
    }))
}

fn snowflake() -> BrushImages {
    let mut sheet = Sheet::blank();
    for arm in 0..6 {
        let turn = arm as f32 * PI / 3.0;
        let at = |r: f32, side: f32| {
            let (s, c) = turn.sin_cos();
            (r * c - side * s, r * s + side * c)
        };
        for i in 0..90 {
            let p = at(i as f32 / 100.0, 0.0);
            sheet.dot(p.0, p.1, 0.032, 0.4, 1.0);
        }
        for (from, long) in [(0.35, 0.24), (0.58, 0.2), (0.76, 0.12)] {
            for side in [-1.0, 1.0] {
                let end = at(from + long * 0.7, side * long);
                sheet.blade(at(from, 0.0), end, 0.0, 0.028, 1.0);
            }
        }
    }
    picture(sheet)
}

fn bubble() -> BrushImages {
    picture(Sheet::from(|x, y| {
        let r = x.hypot(y);
        let rim = ease(0.72, 0.9, r) * ease(0.95, 0.91, r);
        let shine = ease(0.2, 0.04, (x + 0.42).hypot(y + 0.45));
        (0.1 * ease(0.95, 0.91, r)).max(rim * 0.9).max(shine)
    }))
}

fn puff() -> BrushImages {
    picture(Sheet::from(|x, y| {
        let r = x.hypot(y);
        ease(1.0, 0.0, r) * ease(0.25, 0.75, rough(x * 3.0 + 9.0, y * 3.0, 77))
    }))
}

fn strewn(amount: f32, count: u8) -> Scatter {
    Scatter {
        amount,
        both_axes: true,
        count,
        ..Scatter::default()
    }
}

pub fn entries() -> Vec<Entry> {
    let tumbling = |size: f32, angle: f32| Dynamics {
        size_jitter: size,
        angle_jitter: angle,
        ..Dynamics::default()
    };
    let varied = |mix: f32| ColourDynamics {
        hue: 0.04,
        saturation: 0.1,
        brightness: 0.12,
        foreground_background: mix,
        ..ColourDynamics::default()
    };
    let entry = |name, size, spacing, scatter, dynamics, colour, images| -> Entry {
        let settings = BrushSettings {
            spacing,
            scatter,
            dynamics,
            colour,
            ..brush(size)
        };
        (name, settings, images)
    };
    let plain = ColourDynamics::default();
    let turn = tumbling(0.4, 1.0);
    let mut puffs = entry(
        "Soft cloud",
        160.0,
        0.2,
        strewn(0.3, 2),
        turn,
        plain,
        puff(),
    );
    puffs.1.flow = 0.15;
    vec![
        entry(
            "Fine spatter",
            60.0,
            0.4,
            strewn(0.6, 2),
            turn,
            plain,
            drops(110, 0.05, 6),
        ),
        entry(
            "Coarse spatter",
            90.0,
            0.6,
            strewn(0.8, 1),
            turn,
            plain,
            drops(60, 0.13, 15),
        ),
        entry(
            "Sea sponge",
            90.0,
            0.45,
            strewn(0.2, 1),
            turn,
            plain,
            sponge(),
        ),
        entry(
            "Grass",
            70.0,
            0.3,
            Scatter {
                amount: 0.15,
                ..Scatter::default()
            },
            Dynamics {
                flip_x: true,
                ..tumbling(0.5, 0.08)
            },
            varied(0.6),
            grass(),
        ),
        entry(
            "Falling leaves",
            50.0,
            0.9,
            strewn(1.6, 2),
            tumbling(0.6, 1.0),
            varied(0.7),
            leaf(),
        ),
        entry(
            "Stars",
            34.0,
            1.2,
            strewn(2.2, 2),
            tumbling(0.8, 0.2),
            plain,
            star(),
        ),
        entry(
            "Snowflakes",
            38.0,
            1.2,
            strewn(2.2, 2),
            tumbling(0.7, 1.0),
            plain,
            snowflake(),
        ),
        entry(
            "Bubbles",
            46.0,
            1.1,
            strewn(1.6, 2),
            tumbling(0.8, 0.1),
            plain,
            bubble(),
        ),
        puffs,
    ]
}
