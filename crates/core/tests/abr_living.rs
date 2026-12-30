//! 0.3 Phase 19.2: tips that change, through an .abr file and back.

#![allow(clippy::unwrap_used)]

use photogon_core::paint::abr::{read_abr, write_abr};
use photogon_core::paint::preset::BrushPreset;
use photogon_core::paint::tips::{Airbrush, Point};
use photogon_core::paint::{BrushImages, BrushSettings, TipKind};

fn plain(settings: BrushSettings) -> BrushPreset {
    BrushPreset {
        name: "P".into(),
        folder: String::new(),
        settings,
        images: BrushImages::default(),
        mixing: None,
    }
}

/// Percents lose the last bit.
fn close(a: &BrushSettings, b: &BrushSettings) {
    assert_eq!((a.tip, a.erodible.shape), (b.tip, b.erodible.shape));
    let of = |b: &BrushSettings| {
        let a = b.airbrush;
        let e = b.erodible.softness;
        [
            b.size,
            b.hardness,
            b.spacing,
            e,
            a.distortion,
            a.granularity,
            a.spatter,
            a.drops,
        ]
    };
    for (x, y) in of(a).iter().zip(of(b)) {
        assert!((x - y).abs() < 1e-3, "{:?} {:?}", of(a), of(b));
    }
}

#[test]
fn points_that_wear_and_sprays_keep_their_settings() {
    let mut all = Vec::new();
    for (shape, _) in Point::ALL {
        let mut b = BrushSettings {
            tip: TipKind::Erodible,
            ..BrushSettings::default()
        };
        b.erodible.shape = shape;
        b.erodible.softness = 0.3;
        all.push(b);
    }
    let mut spray = BrushSettings {
        tip: TipKind::Airbrush,
        hardness: 0.35,
        ..BrushSettings::default()
    };
    spray.airbrush = Airbrush {
        distortion: 0.2,
        granularity: 0.4,
        spatter: 0.1,
        drops: 60.0,
    };
    all.push(spray);
    let sent: Vec<_> = all.iter().map(|b| plain(*b)).collect();
    let bytes = write_abr(&sent);
    let back = read_abr(&bytes, "x").unwrap().brushes;
    assert_eq!(back.len(), all.len());
    for (a, b) in all.iter().zip(&back) {
        close(a, &b.settings);
        assert!(b.images.tip.is_none());
    }
}
