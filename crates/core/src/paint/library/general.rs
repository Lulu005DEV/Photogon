//! General: plain round tips, an airbrush, a flat one and a spray.

use super::{Entry, brush};
use crate::paint::parts::{Control, Dynamics, Scatter};
use crate::paint::{BrushImages, BrushSettings};

pub fn entries() -> Vec<Entry> {
    let round = |size: f32, hardness: f32, dynamics: Dynamics| BrushSettings {
        hardness,
        dynamics,
        ..brush(size)
    };
    let still = Dynamics::default();
    let by_size = Dynamics {
        size: Control::Pressure,
        size_min: 0.05,
        ..still
    };
    let by_opacity = Dynamics {
        opacity: Control::Pressure,
        ..still
    };
    let list = [
        ("Round, soft edge", round(40.0, 0.0, still)),
        ("Round, firm edge", round(20.0, 1.0, still)),
        ("Round, soft, pen sets size", round(40.0, 0.0, by_size)),
        ("Round, firm, pen sets size", round(20.0, 1.0, by_size)),
        (
            "Round, soft, pen sets opacity",
            round(40.0, 0.0, by_opacity),
        ),
        (
            "Round, firm, pen sets opacity",
            round(20.0, 1.0, by_opacity),
        ),
        (
            "Airbrush",
            BrushSettings {
                flow: 0.08,
                build_up: true,
                spacing: 0.15,
                ..round(120.0, 0.0, still)
            },
        ),
        (
            "Flat marker",
            BrushSettings {
                roundness: 0.2,
                angle: 35.0,
                spacing: 0.05,
                ..round(30.0, 1.0, still)
            },
        ),
        (
            "Loose spray",
            BrushSettings {
                spacing: 0.3,
                scatter: Scatter {
                    amount: 2.5,
                    both_axes: true,
                    count: 3,
                    ..Scatter::default()
                },
                dynamics: Dynamics {
                    size_jitter: 0.6,
                    ..still
                },
                ..round(14.0, 0.5, still)
            },
        ),
    ];
    list.into_iter()
        .map(|(name, settings)| (name, settings, BrushImages::default()))
        .collect()
}
