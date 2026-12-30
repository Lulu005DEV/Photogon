//! Wet Media: bristles, watercolour and ink.

use std::f32::consts::PI;

use super::sheet::{Sheet, ease, noise, rough};
use super::{Entry, brush, picture};
use crate::paint::parts::{Control, Dynamics};
use crate::paint::rng::Rng;
use crate::paint::{BrushImages, BrushSettings};

/// Bristles side by side across the stroke. `bow` curves the row like a fan.
fn row_of_bristles(count: u32, bow: f32, fine: f32, seed: u32) -> BrushImages {
    let mut sheet = Sheet::blank();
    let mut rng = Rng::new(seed);
    for i in 0..count {
        let t = (i as f32 + 0.5 + 0.5 * rng.signed()) / count as f32 * 2.0 - 1.0;
        let y = t * 0.93;
        let x = 0.5 * bow - bow * t * t + 0.07 * rng.signed();
        let thick = fine * (0.6 + 0.8 * rng.unit());
        let strength = 0.35 + 0.65 * rng.unit();
        // Longer along the stroke than across it, so dabs join up.
        for part in -3..=3 {
            sheet.dot(x + part as f32 * 0.025, y, thick, 0.5, strength);
        }
    }
    picture(sheet)
}

fn round_bristles(seed: u32) -> BrushImages {
    let mut sheet = Sheet::blank();
    let mut rng = Rng::new(seed);
    for _ in 0..90 {
        let (turn, r) = (rng.unit() * 2.0 * PI, rng.unit().sqrt() * 0.86);
        let size = 0.035 + 0.05 * rng.unit();
        let strength = 0.3 + 0.7 * rng.unit();
        sheet.dot(r * turn.cos(), r * turn.sin(), size, 0.6, strength);
    }
    picture(sheet)
}

/// A pool of water with an uneven shore.
fn pool(shore: f32, inside: f32, soft: f32, seed: u32) -> BrushImages {
    picture(Sheet::from(|x, y| {
        let r = x.hypot(y);
        let turn = y.atan2(x);
        // Two samples on a circle, so the shore has no seam at the back.
        let bumps = rough(turn.cos() * 2.2 + 5.0, turn.sin() * 2.2 + 5.0, seed) - 0.5;
        let reach = 0.8 + bumps * shore;
        let mottle = 1.0 - inside * noise(x * 4.0 + 3.0, y * 4.0, seed + 5);
        ease(reach, reach * (1.0 - soft), r) * mottle
    }))
}

pub fn entries() -> Vec<Entry> {
    let along = Dynamics {
        follow_direction: true,
        ..Dynamics::default()
    };
    let turning = Dynamics {
        angle_jitter: 1.0,
        size_jitter: 0.15,
        ..Dynamics::default()
    };
    vec![
        (
            "Flat bristle",
            BrushSettings {
                spacing: 0.015,
                flow: 0.14,
                dynamics: along,
                ..brush(56.0)
            },
            row_of_bristles(38, 0.0, 0.034, 5),
        ),
        (
            "Fan bristle",
            BrushSettings {
                spacing: 0.015,
                dynamics: along,
                ..brush(80.0)
            },
            row_of_bristles(26, 0.35, 0.032, 17),
        ),
        (
            "Round bristle",
            BrushSettings {
                spacing: 0.03,
                dynamics: Dynamics {
                    size: Control::Pressure,
                    size_min: 0.4,
                    ..along
                },
                ..brush(36.0)
            },
            round_bristles(9),
        ),
        (
            "Watercolor wash",
            BrushSettings {
                spacing: 0.08,
                opacity: 0.6,
                wet_edges: true,
                dynamics: turning,
                ..brush(70.0)
            },
            pool(0.25, 0.15, 0.25, 33),
        ),
        (
            "Watercolor bloom",
            BrushSettings {
                spacing: 0.25,
                opacity: 0.45,
                flow: 0.6,
                wet_edges: true,
                dynamics: Dynamics {
                    size_jitter: 0.5,
                    ..turning
                },
                ..brush(110.0)
            },
            pool(0.6, 0.45, 0.5, 47),
        ),
        (
            "Ink brush",
            BrushSettings {
                hardness: 0.95,
                spacing: 0.03,
                smoothing: 0.3,
                dynamics: Dynamics {
                    size: Control::Pressure,
                    size_min: 0.08,
                    ..Dynamics::default()
                },
                ..brush(18.0)
            },
            BrushImages::default(),
        ),
        (
            "Chisel marker",
            BrushSettings {
                hardness: 0.9,
                spacing: 0.03,
                opacity: 0.75,
                roundness: 0.28,
                angle: -40.0,
                ..brush(28.0)
            },
            BrushImages::default(),
        ),
    ]
}
