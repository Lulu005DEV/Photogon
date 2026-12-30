//! Adjustments and filters.

#![allow(clippy::unwrap_used)]

use photogon_core::adjust::{self, Adjustment, LevelsChannel};
use photogon_core::filter::{self, Filter};
use photogon_core::select::{self, SelectOp};
use photogon_core::{Document, IRect};

fn grey(v: u8) -> Document {
    Document::new(32, 32, Some([v, v, v, 255]))
}

fn px(d: &Document, x: i32, y: i32) -> [u8; 4] {
    d.active_layer().unwrap().pixels.get8(x, y)
}

fn adjusted(v: u8, a: &Adjustment) -> u8 {
    let mut d = grey(v);
    let id = d.active.unwrap();
    assert!(adjust::apply_to_layer(&mut d, id, a));
    px(&d, 3, 3)[0]
}

#[test]
fn tone_adjustments_move_values_the_right_way() {
    let brighter = Adjustment::BrightnessContrast {
        brightness: 40,
        contrast: 0,
        legacy: false,
    };
    assert!(adjusted(100, &brighter) > 120);
    let plain = Adjustment::BrightnessContrast {
        brightness: 40,
        contrast: 0,
        legacy: true,
    };
    assert_eq!(adjusted(100, &plain), 140, "Use Legacy only adds");
    let mut channels = [LevelsChannel::default(); 5];
    channels[0].black = 100;
    assert_eq!(adjusted(100, &Adjustment::Levels(channels)), 0);
    let line = vec![(0, 0), (255, 255)];
    let curves = Adjustment::Curves([
        vec![(0, 255), (255, 0)],
        line.clone(),
        line.clone(),
        line.clone(),
        line,
    ]);
    assert_eq!(adjusted(100, &curves), 155);
    assert_eq!(adjusted(100, &Adjustment::Invert), 155);
    assert_eq!(adjusted(100, &Adjustment::Threshold { level: 128 }), 0);
}

#[test]
fn hue_rotation_and_desaturation() {
    let mut d = Document::new(8, 8, Some([255, 0, 0, 255]));
    let id = d.active.unwrap();
    let turn = Adjustment::HueSaturation {
        hue: 120,
        saturation: 0,
        lightness: 0,
        colorize: false,
        ranges: None,
        limits: None,
    };
    assert!(adjust::apply_to_layer(&mut d, id, &turn));
    assert_eq!(px(&d, 0, 0), [0, 255, 0, 255]);
    assert!(adjust::apply_to_layer(&mut d, id, &Adjustment::Desaturate));
    let p = px(&d, 0, 0);
    assert!(p[0] == p[1] && p[1] == p[2]);
}

#[test]
fn adjustments_stay_inside_the_selection() {
    let mut d = grey(100);
    let id = d.active.unwrap();
    let shape = select::rectangle(IRect::new(0, 0, 8, 8), d.canvas());
    select::apply(&mut d, shape, SelectOp::Replace, 0.0);
    assert!(adjust::apply_to_layer(&mut d, id, &Adjustment::Invert));
    assert_eq!((px(&d, 2, 2)[0], px(&d, 20, 20)[0]), (155, 100));
}

/// White square on a black layer.
fn spot() -> Document {
    let mut d = Document::new(32, 32, Some([0, 0, 0, 255]));
    let layer = d.active_layer_mut().unwrap();
    layer.write_canvas8(IRect::new(12, 12, 8, 8), &[[255; 4]; 64]);
    d
}

fn filtered(f: Filter) -> Document {
    let mut d = spot();
    let id = d.active.unwrap();
    assert!(filter::apply_to_layer(&mut d, id, f));
    d
}

#[test]
fn blurs_spread_and_sharpening_overshoots() {
    for f in [
        Filter::GaussianBlur { radius: 3.0 },
        Filter::BoxBlur { radius: 3 },
        Filter::MotionBlur {
            angle: 0.0,
            distance: 8,
        },
    ] {
        let d = filtered(f);
        let outside = px(&d, 10, 16)[0];
        assert!(outside > 0 && outside < 255, "{f:?} gave {outside}");
        assert_eq!(px(&d, 0, 0)[3], 255, "{f:?} keeps the border opaque");
    }
    let sharp = filtered(Filter::Sharpen { amount: 1.0 });
    assert_eq!(px(&sharp, 11, 16)[0], 0);
    assert_eq!(px(&sharp, 12, 16)[0], 255);
}

#[test]
fn noise_median_and_mosaic() {
    let noisy = filtered(Filter::AddNoise {
        amount: 0.2,
        gaussian: false,
        monochrome: true,
    });
    let values: Vec<u8> = (0..8).map(|x| px(&noisy, x, 2)[0]).collect();
    assert!(values.windows(2).any(|w| w[0] != w[1]));
    let clean = filtered(Filter::Median { radius: 1 });
    assert_eq!(px(&clean, 16, 16)[0], 255);
    let blocks = filtered(Filter::Mosaic { cell: 32 });
    assert_eq!(px(&blocks, 0, 0), px(&blocks, 31, 31));
}

#[test]
fn every_filter_runs() {
    for f in [
        Filter::UnsharpMask {
            radius: 2.0,
            amount: 1.0,
            threshold: 4,
        },
        Filter::HighPass { radius: 2.0 },
        Filter::Emboss {
            angle: 135.0,
            height: 2.0,
            amount: 1.0,
        },
        Filter::FindEdges,
        Filter::Vignette { amount: 0.8 },
    ] {
        filtered(f);
    }
}
