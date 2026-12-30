//! PSD round trips of adjustment layers, masks, clipping and effects.

#![allow(clippy::unwrap_used)]

use photogon_core::adjust::{Adjustment, LevelsChannel};
use photogon_core::blend::BlendMode;
use photogon_core::composite::flatten;
use photogon_core::doc::{DropShadow, OuterGlow, Outline, StrokePosition};
use photogon_core::io::psd;
use photogon_core::tile::Plane;
use photogon_core::{Document, IRect, Layer, LayerKind};

fn adjustments() -> Vec<Adjustment> {
    let levels = LevelsChannel {
        black: 10,
        white: 230,
        gamma: 1.4,
        out_black: 5,
        out_white: 250,
    };
    let curve = vec![(0, 0), (64, 90), (255, 255)];
    let straight = vec![(0, 0), (255, 255)];
    let hue = |colorize| Adjustment::HueSaturation {
        hue: 40,
        saturation: 20,
        lightness: -10,
        colorize,
        ranges: None,
        limits: None,
    };
    vec![
        Adjustment::BrightnessContrast {
            brightness: 25,
            contrast: -15,
            legacy: false,
        },
        Adjustment::Levels([
            levels,
            LevelsChannel::default(),
            levels,
            Default::default(),
            Default::default(),
        ]),
        Adjustment::Curves([
            curve.clone(),
            straight.clone(),
            curve,
            straight.clone(),
            straight,
        ]),
        hue(false),
        hue(true),
        Adjustment::Exposure {
            stops: 0.5,
            offset: 0.25,
            gamma: 1.5,
        },
        Adjustment::Vibrance {
            vibrance: 30,
            saturation: -20,
        },
        Adjustment::ColorBalance {
            shadows: [10, -20, 30],
            midtones: [-5, 0, 5],
            highlights: [1, 2, 3],
            keep_luminosity: true,
        },
        Adjustment::GradientMap {
            dark: [20, 0, 60, 255],
            light: [255, 200, 90, 255],
            ramp: None,
        },
        Adjustment::Invert,
        Adjustment::Threshold { level: 90 },
        Adjustment::Posterize { levels: 6 },
    ]
}

fn round_trip(doc: &Document) -> Document {
    let (bytes, warnings) = psd::to_bytes(doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let loaded = psd::from_bytes(&bytes).unwrap();
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    loaded.doc
}

fn top(doc: &Document) -> &Layer {
    doc.layer(*doc.root().last().unwrap()).unwrap()
}

#[test]
fn every_adjustment_survives() {
    for settings in adjustments() {
        let mut doc = Document::new(64, 48, Some([120, 80, 200, 255]));
        let kind = LayerKind::Adjustment(Box::new(settings.clone()));
        let layer = Layer::new(doc.allocate_id(), "Adjust", kind);
        doc.insert_top(layer);
        let back = round_trip(&doc);
        let LayerKind::Adjustment(read) = &top(&back).props.kind else {
            panic!("{settings:?} came back as {:?}", top(&back).props.kind);
        };
        assert_eq!(**read, settings);
        assert_eq!(flatten(&back), flatten(&doc), "{settings:?}");
    }
}

fn red_square(doc: &mut Document, name: &str, rect: IRect) -> Layer {
    let mut layer = Layer::raster(doc.allocate_id(), name);
    layer.write_canvas8(rect, &vec![[220, 40, 40, 255]; rect.area()]);
    layer
}

#[test]
fn masks_and_clipping_survive() {
    for (fill, disabled) in [(0u8, false), (255, false), (0, true)] {
        let mut doc = Document::new(200, 150, Some([255, 255, 255, 255]));
        let mut base = red_square(&mut doc, "Base", IRect::new(20, 20, 120, 90));
        let mut mask = Plane::new(fill);
        for y in 40..80 {
            for x in 30..90 {
                mask.set(x, y, 128);
            }
        }
        base.mask = Some(mask);
        base.props.mask_disabled = disabled;
        doc.insert_top(base);
        let mut clipped = red_square(&mut doc, "Clipped", IRect::new(0, 0, 60, 60));
        clipped.props.clipped = true;
        doc.insert_top(clipped);
        let back = round_trip(&doc);
        assert!(top(&back).props.clipped);
        let base = back.layer(back.root()[1]).unwrap();
        assert_eq!(base.props.mask_disabled, disabled);
        let mask = base.mask.as_ref().unwrap();
        assert_eq!(mask.fill(), fill);
        assert_eq!((mask.get(30, 40), mask.get(89, 79)), (128, 128));
        assert_eq!((mask.get(29, 40), mask.get(90, 79)), (fill, fill));
        assert_eq!(flatten(&back), flatten(&doc), "fill {fill} off {disabled}");
    }
}

#[test]
fn layer_effects_survive() {
    let mut doc = Document::new(160, 120, Some([255, 255, 255, 255]));
    let mut layer = red_square(&mut doc, "Styled", IRect::new(40, 30, 60, 50));
    layer.props.effects.drop_shadow = vec![DropShadow {
        color: [10, 20, 30, 255],
        opacity: 0.5,
        angle: 45.0,
        global_light: false,
        distance: 8.0,
        size: 6.0,
        blend: BlendMode::Normal,
        ..DropShadow::default()
    }];
    layer.props.effects.outer_glow = Some(OuterGlow {
        color: [0, 200, 100, 255],
        opacity: 0.75,
        size: 9.0,
        blend: BlendMode::Normal,
        ..OuterGlow::default()
    });
    layer.props.effects.stroke = vec![Outline {
        color: [0, 0, 255, 255],
        opacity: 1.0,
        size: 4.0,
        position: StrokePosition::Inside,
        ..Outline::default()
    }];
    let wanted = layer.props.effects.clone();
    doc.insert_top(layer);
    let back = round_trip(&doc);
    assert_eq!(top(&back).props.effects, wanted);
    assert_eq!(flatten(&back), flatten(&doc));
}
