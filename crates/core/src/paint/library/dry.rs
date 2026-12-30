//! Dry Media: tips with paper grain in them.

use super::sheet::{Sheet, ease, repeating, rough};
use super::{Entry, brush, picture, textured};
use crate::paint::parts::{Control, Dynamics, Scatter, Texture};
use crate::paint::{BrushImages, BrushSettings, Mask};

/// A worn block with a grainy face: chalk, pastel and crayon.
fn block(half: (f32, f32), wear: f32, grain: f32, seed: u32) -> BrushImages {
    picture(Sheet::from(|x, y| {
        let ragged = (rough(x * 5.0, y * 5.0, seed) - 0.5) * wear;
        let out = (x.abs() / half.0).max(y.abs() / half.1) + ragged;
        let speck = rough(x * 34.0, y * 34.0, seed + 9);
        ease(1.0, 0.86, out) * (1.0 - grain * ease(0.62, 0.38, speck))
    }))
}

/// Streaks running along the stroke, as charcoal and a dry brush leave.
fn streaks(tall: f32, count: f32, gaps: f32, seed: u32) -> BrushImages {
    picture(Sheet::from(|x, y| {
        let line = rough(x * 1.6 + 7.0, y * count, seed);
        let edge = 1.0 - (x / 0.34).powi(2) - (y / tall).powi(4);
        let ragged = (rough(x * 9.0, y * 9.0, seed + 3) - 0.5) * 0.7;
        ease(-0.1, 0.35, edge + ragged) * ease(gaps - 0.09, gaps + 0.09, line)
    }))
}

/// Paper tooth: a fine grain, large enough that its repeat does not show.
fn tooth(contrast: f32) -> std::sync::Arc<Mask> {
    let side = 256usize;
    let at = |i: usize| {
        let (x, y) = ((i % side) as f32, (i / side) as f32);
        let grain = |cell: f32, seed| repeating(x / cell, y / cell, side as f32 / cell, seed);
        let v = grain(2.0, 1) * 0.3 + grain(4.0, 2) * 0.45 + grain(8.0, 3) * 0.25;
        (ease(0.5 - contrast, 0.5 + contrast, v) * 255.0) as u8
    };
    std::sync::Arc::new(Mask {
        w: side as u32,
        h: side as u32,
        data: (0..side * side).map(at).collect(),
    })
}

fn paper(depth: f32, scale: f32) -> Texture {
    Texture {
        enabled: true,
        depth,
        scale,
        invert: false,
        ..Texture::default()
    }
}

pub fn entries() -> Vec<Entry> {
    let turning = |jitter: f32| Dynamics {
        angle_jitter: jitter,
        size_jitter: 0.12,
        flow: Control::Off,
        ..Dynamics::default()
    };
    let along = Dynamics {
        follow_direction: true,
        ..Dynamics::default()
    };
    vec![
        (
            "Chalk stick",
            BrushSettings {
                spacing: 0.06,
                dynamics: turning(0.05),
                texture: paper(0.75, 60.0),
                ..brush(34.0)
            },
            textured(block((0.84, 0.4), 0.35, 0.75, 3), tooth(0.16)),
        ),
        (
            "Chalk, broad side",
            BrushSettings {
                spacing: 0.05,
                flow: 0.55,
                dynamics: along,
                texture: paper(0.9, 90.0),
                ..brush(90.0)
            },
            textured(block((0.22, 0.82), 0.4, 0.85, 14), tooth(0.14)),
        ),
        (
            "Charcoal stick",
            BrushSettings {
                spacing: 0.05,
                flow: 0.6,
                dynamics: Dynamics {
                    opacity: Control::Pressure,
                    opacity_min: 0.2,
                    ..along
                },
                texture: paper(0.8, 45.0),
                ..brush(46.0)
            },
            textured(streaks(0.9, 13.0, 0.47, 21), tooth(0.2)),
        ),
        (
            "Charcoal dust",
            BrushSettings {
                spacing: 0.12,
                flow: 0.22,
                scatter: Scatter {
                    amount: 0.25,
                    both_axes: true,
                    count: 2,
                    ..Scatter::default()
                },
                dynamics: turning(1.0),
                texture: paper(0.65, 70.0),
                ..brush(80.0)
            },
            textured(
                picture(Sheet::from(|x, y| {
                    let r = x.hypot(y);
                    ease(1.0, 0.1, r) * ease(0.35, 0.7, rough(x * 14.0, y * 14.0, 40))
                })),
                tooth(0.22),
            ),
        ),
        (
            "Pencil grain",
            BrushSettings {
                spacing: 0.15,
                flow: 0.85,
                dynamics: Dynamics {
                    size: Control::Pressure,
                    size_min: 0.5,
                    opacity: Control::Pressure,
                    opacity_min: 0.25,
                    ..turning(1.0)
                },
                texture: paper(0.85, 35.0),
                ..brush(5.0)
            },
            textured(block((0.8, 0.8), 0.5, 0.5, 51), tooth(0.2)),
        ),
        (
            "Pencil, side of the lead",
            BrushSettings {
                spacing: 0.05,
                flow: 0.3,
                dynamics: along,
                texture: paper(0.95, 40.0),
                ..brush(28.0)
            },
            textured(
                picture(Sheet::from(|x, y| {
                    let edge = 1.0 - (x / 0.3).powi(2) - (y / 0.96).powi(2);
                    ease(0.0, 0.7, edge) * (0.55 + 0.45 * rough(x * 20.0, y * 20.0, 60))
                })),
                tooth(0.13),
            ),
        ),
        (
            "Pastel block",
            BrushSettings {
                spacing: 0.08,
                flow: 0.8,
                dynamics: turning(0.03),
                texture: paper(0.55, 110.0),
                ..brush(60.0)
            },
            textured(block((0.8, 0.72), 0.22, 0.5, 71), tooth(0.2)),
        ),
        (
            "Dry brush",
            BrushSettings {
                spacing: 0.03,
                dynamics: along,
                ..brush(64.0)
            },
            streaks(0.9, 24.0, 0.55, 83),
        ),
    ]
}
