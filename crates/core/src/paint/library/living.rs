//! Tips that change while they paint: bundles of bristles, points that wear
//! off, and airbrushes.

use super::{Entry, brush};
use crate::paint::tips::{Airbrush, Bristle, Bundle, Erodible, Point};
use crate::paint::{BrushImages, BrushSettings, Control, Dynamics, TipKind};

fn bundle(shape: Bundle, size: f32, (bristles, thickness, stiffness): (f32, f32, f32)) -> Entry {
    let settings = BrushSettings {
        tip: TipKind::Bristle,
        bristle: Bristle {
            shape,
            bristles,
            thickness,
            stiffness,
            ..Bristle::default()
        },
        spacing: 0.02,
        ..brush(size)
    };
    ("", settings, BrushImages::default())
}

fn point(shape: Point, size: f32, softness: f32) -> Entry {
    let settings = BrushSettings {
        tip: TipKind::Erodible,
        erodible: Erodible { shape, softness },
        spacing: 0.04,
        dynamics: Dynamics {
            opacity: Control::Pressure,
            opacity_min: 0.3,
            ..Dynamics::default()
        },
        ..brush(size)
    };
    ("", settings, BrushImages::default())
}

fn spray(size: f32, airbrush: Airbrush) -> Entry {
    let settings = BrushSettings {
        tip: TipKind::Airbrush,
        airbrush,
        hardness: 0.0,
        flow: 0.15,
        spacing: 0.08,
        build_up: true,
        ..brush(size)
    };
    ("", settings, BrushImages::default())
}

fn named(name: &'static str, entry: Entry) -> Entry {
    (name, entry.1, entry.2)
}

pub fn entries() -> Vec<Entry> {
    let drops = |distortion, granularity, spatter, drops| Airbrush {
        distortion,
        granularity,
        spatter,
        drops,
    };
    vec![
        named(
            "Round bristles",
            bundle(Bundle::RoundBlunt, 36.0, (0.4, 0.35, 0.6)),
        ),
        named(
            "Pointed bristles",
            bundle(Bundle::RoundPoint, 30.0, (0.6, 0.3, 0.5)),
        ),
        named(
            "Flat bristles",
            bundle(Bundle::FlatBlunt, 46.0, (0.4, 0.35, 0.7)),
        ),
        named(
            "Loose fan",
            bundle(Bundle::FlatFan, 70.0, (0.18, 0.25, 0.2)),
        ),
        named("Wearing pencil", point(Point::Point, 14.0, 0.35)),
        named("Wearing crayon", point(Point::Round, 34.0, 0.7)),
        named("Wearing chalk edge", point(Point::Flat, 40.0, 0.5)),
        named("Fine spray", spray(110.0, drops(0.6, 0.25, 0.0, 0.0))),
        named("Spitting spray", spray(130.0, drops(0.6, 0.5, 0.06, 40.0))),
    ]
}
