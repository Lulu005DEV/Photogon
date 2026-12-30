//! Layer styles through PSD files: what is kept, and what is warned about.

#![allow(clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::color::WHITE;
use photogon_core::doc::*;
use photogon_core::fill::{Builtin, ColorRamp, GradientFill, PatternFill, PatternRef};
use photogon_core::io::psd;
use photogon_core::{Document, IRect, Layer};

const RED: [u8; 4] = [255, 0, 0, 255];

fn doc_with(fx: LayerEffects) -> Document {
    let mut doc = Document::new(64, 64, Some(WHITE));
    let rect = IRect::new(10, 10, 30, 30);
    let mut layer = Layer::raster(doc.allocate_id(), "Styled");
    layer.write_canvas8(rect, &vec![RED; rect.area()]);
    layer.props.effects = fx;
    doc.insert_top(layer);
    doc
}

fn styled(doc: &Document) -> &Layer {
    doc.layers().find(|l| l.props.name == "Styled").unwrap()
}

fn ramp() -> GradientFill {
    let mut ramp = ColorRamp::two([255, 200, 0, 255], [200, 0, 100, 255]);
    ramp.stops
        .insert(1, photogon_core::fill::Stop::new(0.5, [255, 0, 0, 255]));
    let clear = |pos, opacity| photogon_core::fill::Clear {
        pos,
        opacity,
        mid: 0.5,
    };
    ramp.clear = vec![clear(0.0, 1.0), clear(0.5, 0.5), clear(1.0, 1.0)];
    GradientFill {
        ramp,
        shape: photogon_core::paint::gradient::GradientShape::Radial,
        angle: 45.0,
        scale: 80.0,
        reverse: true,
        offset: (10.0, -20.0),
        dither: false,
    }
}

fn everything() -> LayerEffects {
    let shadow = |angle: f32, color| Shadow {
        angle,
        global_light: false,
        color,
        spread: 20.0,
        ..Shadow::default()
    };
    let cone = Shadow {
        contour: Contour::preset(1),
        ..shadow(90.0, [5, 5, 5, 255])
    };
    LayerEffects {
        drop_shadow: vec![shadow(30.0, [1, 2, 3, 255]), shadow(200.0, [9, 8, 7, 255])],
        inner_shadow: vec![Shadow::inner(), cone],
        outer_glow: Some(Glow {
            spread: 10.0,
            noise: 20.0,
            ..Glow::default()
        }),
        inner_glow: Some(Glow {
            source: GlowSource::Center,
            technique: GlowTechnique::Precise,
            ..Glow::inner()
        }),
        bevel: Some(Bevel {
            style: BevelStyle::Emboss,
            technique: BevelTechnique::ChiselSoft,
            up: false,
            depth: 150.0,
            soften: 2.0,
            global_light: false,
            angle: 70.0,
            altitude: 40.0,
            gloss: Contour::preset(3),
            ..Bevel::default()
        }),
        satin: Some(Satin::default()),
        color_overlay: vec![
            ColorOverlay::default(),
            ColorOverlay {
                blend: BlendMode::Overlay,
                color: [0, 90, 200, 255],
                opacity: 0.5,
                ..ColorOverlay::default()
            },
        ],
        gradient_overlay: vec![GradientOverlay {
            gradient: ramp(),
            blend: BlendMode::Multiply,
            opacity: 0.7,
            ..GradientOverlay::default()
        }],
        pattern_overlay: None,
        stroke: vec![
            Outline::default(),
            Outline {
                fill: StrokeFill::Gradient(ramp()),
                position: StrokePosition::Center,
                size: 5.0,
                ..Outline::default()
            },
        ],
        hidden: false,
    }
}

/// Whole percents are all a PSD had room for once.
fn kept(mut fx: LayerEffects) -> LayerEffects {
    fx.outer_glow
        .iter_mut()
        .for_each(|g| g.noise = g.noise.round());
    fx
}

#[test]
fn every_effect_with_several_copies_survives() {
    let fx = everything();
    let doc = doc_with(fx.clone());
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    // Lets another reader check the file: PHOTOGON_DUMP=/path/to/out.psd
    if let Some(path) = std::env::var_os("PHOTOGON_DUMP") {
        std::fs::write(path, &bytes).unwrap();
    }
    let back = psd::from_bytes(&bytes).unwrap();
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    let got = &styled(&back.doc).props.effects;
    let want = kept(fx);
    assert_eq!(got.drop_shadow, want.drop_shadow);
    assert_eq!(got.inner_shadow, want.inner_shadow);
    assert_eq!(got.outer_glow, want.outer_glow);
    assert_eq!(got.inner_glow, want.inner_glow);
    assert_eq!(got.bevel, want.bevel);
    assert_eq!(got.satin, want.satin);
    assert_eq!(got.color_overlay, want.color_overlay);
    assert_eq!(got.gradient_overlay, want.gradient_overlay);
    assert_eq!(got.stroke, want.stroke);
}

#[test]
fn noise_contours_gradient_glows_and_patterns_survive() {
    let fx = LayerEffects {
        drop_shadow: vec![Shadow {
            noise: 30.0,
            contour: Contour::preset(1),
            ..Shadow::default()
        }],
        outer_glow: Some(Glow {
            gradient: Some(ramp()),
            technique: GlowTechnique::Precise,
            ..Glow::default()
        }),
        pattern_overlay: Some(PatternOverlay::default()),
        stroke: vec![Outline {
            fill: StrokeFill::Pattern(PatternFill {
                pattern: PatternRef::Builtin(Builtin::Dots),
                ..PatternFill::default()
            }),
            ..Outline::default()
        }],
        ..Default::default()
    };
    let (bytes, warnings) = psd::to_bytes(&doc_with(fx.clone())).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let back = psd::from_bytes(&bytes).unwrap();
    let got = &styled(&back.doc).props.effects;
    assert_eq!(got.drop_shadow, fx.drop_shadow);
    let (a, b) = (
        got.outer_glow.as_ref().unwrap(),
        fx.outer_glow.as_ref().unwrap(),
    );
    assert_eq!(a.technique, b.technique);
    let ramp_of = |g: &Glow| g.gradient.as_ref().unwrap().ramp.clone();
    assert_eq!(ramp_of(a), ramp_of(b));
    // A built-in pattern comes back as one of the file's own.
    let tile = |p: &PatternFill| p.tile(&back.doc.extras.patterns).pixels;
    let dots = PatternFill::default().tile(&[]).pixels;
    assert_eq!(tile(&got.pattern_overlay.as_ref().unwrap().pattern), dots);
    let StrokeFill::Pattern(line) = &got.stroke[0].fill else {
        panic!("{:?}", got.stroke[0].fill);
    };
    assert_eq!(tile(line), dots);
}

#[test]
fn switched_off_effects_stay_switched_off() {
    let mut fx = everything();
    fx.drop_shadow.truncate(1);
    fx.set_enabled(false);
    let (bytes, _) = psd::to_bytes(&doc_with(fx)).unwrap();
    let back = psd::from_bytes(&bytes).unwrap().doc;
    let got = &styled(&back).props.effects;
    assert_eq!(got.count(), 12);
    assert!(!got.any_enabled());
}

#[test]
fn the_switch_for_all_effects_keeps_each_ones_own() {
    let mut fx = everything();
    fx.drop_shadow.truncate(1);
    fx.stroke[0].enabled = false;
    fx.hidden = true;
    let doc = doc_with(fx);
    let (bytes, _) = psd::to_bytes(&doc).unwrap();
    let back = psd::from_bytes(&bytes).unwrap().doc;
    let got = &styled(&back).props.effects;
    assert!(got.hidden && !got.any_enabled());
    assert!(!got.stroke[0].enabled && got.stroke[1].enabled);
}

#[test]
fn one_of_each_round_trips_and_can_be_dumped_for_other_readers() {
    let mut fx = everything();
    fx.drop_shadow.truncate(1);
    fx.inner_shadow.truncate(1);
    fx.color_overlay.truncate(1);
    fx.stroke.truncate(1);
    let (bytes, warnings) = psd::to_bytes(&doc_with(fx.clone())).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    if let Some(path) = std::env::var_os("PHOTOGON_DUMP_SINGLE") {
        std::fs::write(path, &bytes).unwrap();
    }
    let back = psd::from_bytes(&bytes).unwrap();
    assert_eq!(styled(&back.doc).props.effects, kept(fx));
}
