//! 0.3 Phase 19.5 and 19.6: noise gradients and smooth contours, drawn and
//! through PSD and Photogon files.

#![allow(clippy::unwrap_used)]

use photogon_core::adjust::Adjustment;
use photogon_core::color::WHITE;
use photogon_core::composite::flatten;
use photogon_core::doc::*;
use photogon_core::fill::{ColorRamp, Fill, GradientFill, Noise, NoiseModel};
use photogon_core::io::psd;
use photogon_core::{Document, IRect, Layer, LayerId};

fn noise() -> Noise {
    Noise {
        seed: 4242,
        roughness: 75.0,
        model: NoiseModel::Hsb,
        min: [0.1, 0.2, 0.3, 0.4],
        max: [0.9, 0.8, 0.7, 0.6],
        restrict: true,
        transparency: true,
    }
}

fn rolled() -> GradientFill {
    GradientFill {
        ramp: ColorRamp::rolled(noise()),
        ..GradientFill::default()
    }
}

/// A square with everything that can have a noise gradient, a fill layer and
/// a Gradient Map.
fn page(fx: LayerEffects) -> Document {
    let mut doc = Document::new(64, 64, Some(WHITE));
    let rect = IRect::new(10, 10, 30, 30);
    let mut layer = Layer::raster(doc.allocate_id(), "Styled");
    layer.write_canvas8(rect, &vec![[255, 0, 0, 255]; rect.area()]);
    layer.props.effects = fx;
    doc.insert_top(layer);
    doc
}

fn fill_layer(id: LayerId, g: GradientFill) -> Layer {
    Layer::new(id, "Fill", LayerKind::Fill(Box::new(Fill::Gradient(g))))
}

fn styled(doc: &Document) -> &LayerEffects {
    let layer = doc.layers().find(|l| l.props.name == "Styled").unwrap();
    &layer.props.effects
}

fn near(a: &Noise, b: &Noise) {
    let c = Noise {
        min: b.min,
        max: b.max,
        roughness: b.roughness,
        ..*a
    };
    assert_eq!(c, *b);
    assert!((a.roughness - b.roughness).abs() < 0.1);
    for k in 0..4 {
        assert!((a.min[k] - b.min[k]).abs() < 0.006 && (a.max[k] - b.max[k]).abs() < 0.006);
    }
}

#[test]
fn a_noise_gradient_is_drawn_in_bands_and_differs_with_its_number() {
    let mut doc = page(LayerEffects::default());
    let mut fill = rolled();
    fill.ramp = ColorRamp::rolled(Noise {
        transparency: false,
        ..noise()
    });
    fill.angle = 0.0;
    let id = doc.allocate_id();
    doc.insert_top(fill_layer(id, fill.clone()));
    let one = flatten(&doc);
    let row: Vec<_> = one[32 * 64..33 * 64].to_vec();
    let turns = row.windows(2).filter(|w| w[0] != w[1]).count();
    assert!(turns > 30, "{turns}");
    fill.ramp = ColorRamp::rolled(Noise { seed: 7, ..noise() });
    let mut other = page(LayerEffects::default());
    other.insert_top(fill_layer(id, fill));
    assert_ne!(one, flatten(&other));
}

#[test]
fn noise_gradients_go_through_a_psd() {
    let fx = LayerEffects {
        gradient_overlay: vec![GradientOverlay {
            gradient: rolled(),
            ..GradientOverlay::default()
        }],
        outer_glow: Some(Glow {
            gradient: Some(rolled()),
            ..Glow::default()
        }),
        stroke: vec![Outline {
            fill: StrokeFill::Gradient(rolled()),
            ..Outline::default()
        }],
        ..LayerEffects::default()
    };
    let mut doc = page(fx);
    let id = doc.allocate_id();
    doc.insert_top(fill_layer(id, rolled()));
    let id = doc.allocate_id();
    let map = Adjustment::GradientMap {
        dark: [0, 0, 0, 255],
        light: WHITE,
        ramp: Some(ColorRamp::rolled(noise())),
    };
    doc.insert_top(Layer::new(id, "Map", LayerKind::Adjustment(Box::new(map))));
    let bytes = psd::to_bytes(&doc).unwrap().0;
    let back = psd::from_bytes(&bytes).unwrap();
    let fx = styled(&back.doc);
    let of = |r: &ColorRamp| r.noise.unwrap();
    near(&of(&fx.gradient_overlay[0].gradient.ramp), &noise());
    near(
        &of(&fx
            .outer_glow
            .as_ref()
            .unwrap()
            .gradient
            .as_ref()
            .unwrap()
            .ramp),
        &noise(),
    );
    let StrokeFill::Gradient(g) = &fx.stroke[0].fill else {
        panic!("the stroke lost its gradient");
    };
    near(&of(&g.ramp), &noise());
    let mut found = 0;
    for layer in back.doc.layers() {
        match &layer.props.kind {
            LayerKind::Fill(f) => {
                let Fill::Gradient(g) = &**f else { continue };
                near(&of(&g.ramp), &noise());
                found += 1;
            }
            LayerKind::Adjustment(a) => {
                let Adjustment::GradientMap { ramp, .. } = &**a else {
                    continue;
                };
                near(&of(ramp.as_ref().unwrap()), &noise());
                found += 1;
            }
            _ => {}
        }
    }
    let kinds: Vec<_> = back.doc.layers().map(|l| &l.props.kind).collect();
    assert_eq!(found, 2, "{:?} {}", back.warnings, kinds.len());
}

fn wave() -> Contour {
    let mut c = Contour::lines(vec![
        (0.0, 0.0),
        (51.0 / 255.0, 1.0),
        (102.0 / 255.0, 0.2),
        (204.0 / 255.0, 0.8),
        (1.0, 0.0),
    ]);
    c.set_smooth(1, true);
    c.set_smooth(3, true);
    c
}

#[test]
fn smooth_points_of_contours_go_through_a_psd_in_every_effect() {
    let shadow = Shadow {
        contour: wave(),
        ..Shadow::default()
    };
    let fx = LayerEffects {
        drop_shadow: vec![shadow.clone()],
        inner_shadow: vec![shadow],
        outer_glow: Some(Glow {
            contour: wave(),
            ..Glow::default()
        }),
        satin: Some(Satin {
            contour: wave(),
            ..Satin::default()
        }),
        bevel: Some(Bevel {
            gloss: wave(),
            contour: Contour::preset(8),
            contour_on: true,
            ..Bevel::default()
        }),
        ..LayerEffects::default()
    };
    let doc = page(fx);
    let back = psd::from_bytes(&psd::to_bytes(&doc).unwrap().0).unwrap();
    let fx = styled(&back.doc);
    let all = [
        &fx.drop_shadow[0].contour,
        &fx.inner_shadow[0].contour,
        &fx.outer_glow.as_ref().unwrap().contour,
        &fx.satin.as_ref().unwrap().contour,
        &fx.bevel.as_ref().unwrap().gloss,
    ];
    for c in all {
        assert_eq!(c.smooth, [false, true, false, true, false]);
        assert!((c.points[1].0 - 0.2).abs() < 1e-3 && c.points.len() == 5);
    }
    let bent = &fx.bevel.as_ref().unwrap().contour;
    assert_eq!(bent.preset_index(), Some(8), "{bent:?}");
}

#[test]
fn a_smooth_contour_is_drawn_differently_from_one_with_corners() {
    let with = |c: Contour| {
        let glow = Glow {
            contour: c,
            size: 20.0,
            color: [10, 20, 30, 255],
            blend: photogon_core::blend::BlendMode::Normal,
            ..Glow::default()
        };
        flatten(&page(LayerEffects {
            outer_glow: Some(glow),
            ..LayerEffects::default()
        }))
    };
    let mut corners = wave();
    corners.smooth.clear();
    assert_ne!(with(wave()), with(corners));
}
