//! Layer styles drawn with known pixel values: shadows, glows, satin, bevel.

#![allow(clippy::unwrap_used)]

mod support_styles;

use photogon_core::Document;
use photogon_core::blend::BlendMode;
use photogon_core::doc::*;
use photogon_core::fill::{ColorRamp, GradientFill};
use support_styles::*;

#[test]
fn inner_shadow_darkens_the_lit_edges_only() {
    let doc = styled(LayerEffects {
        inner_shadow: vec![Shadow::inner()],
        ..Default::default()
    });
    let (left, right) = (at(&doc, 36, 50), at(&doc, 63, 50));
    assert!(light(left) < light(RED) - 40, "lit edge {left:?}");
    assert!(light(left) < light(right), "{left:?} vs {right:?}");
    assert_eq!(at(&doc, 50, 50), RED, "the middle is untouched");
    assert_eq!(at(&doc, 20, 50), WHITE, "nothing outside");
}

#[test]
fn inner_glow_comes_from_the_edge_or_the_middle() {
    let white = Glow {
        blend: BlendMode::Normal,
        color: WHITE,
        opacity: 1.0,
        size: 8.0,
        ..Glow::inner()
    };
    let edge = styled(LayerEffects {
        inner_glow: Some(white.clone()),
        ..Default::default()
    });
    assert!(at(&edge, 36, 50)[1] > 120 && at(&edge, 50, 50) == RED);
    let middle = Glow {
        source: GlowSource::Center,
        ..white
    };
    let doc = styled(LayerEffects {
        inner_glow: Some(middle),
        ..Default::default()
    });
    assert!(at(&doc, 50, 50)[1] > 200 && at(&doc, 36, 50)[1] < 120);
}

#[test]
fn satin_shades_inside_the_shape_only() {
    let doc = styled(LayerEffects {
        satin: Some(Satin::default()),
        ..Default::default()
    });
    let shaded = (36..64).filter(|&x| at(&doc, x, 50) != RED).count();
    assert!(shaded > 5, "bands appear: {shaded}");
    assert_eq!(at(&doc, 30, 50), WHITE);
    assert_eq!(at(&doc, 70, 50), WHITE);
}

#[test]
fn a_raised_bevel_lights_the_edge_facing_the_light() {
    let bevel = |up| Bevel {
        up,
        size: 6.0,
        ..Bevel::default()
    };
    let raised = styled(LayerEffects {
        bevel: Some(bevel(true)),
        ..Default::default()
    });
    let pressed = styled(LayerEffects {
        bevel: Some(bevel(false)),
        ..Default::default()
    });
    // The default light comes from the upper left.
    assert!(light(at(&raised, 37, 50)) > light(at(&raised, 62, 50)));
    assert!(light(at(&pressed, 37, 50)) < light(at(&pressed, 62, 50)));
    assert_eq!(at(&raised, 50, 50), RED, "the flat middle keeps its color");
}

#[test]
fn outer_bevels_reach_outside_and_inner_ones_do_not() {
    let make = |style| {
        styled(LayerEffects {
            bevel: Some(Bevel {
                style,
                size: 6.0,
                ..Bevel::default()
            }),
            ..Default::default()
        })
    };
    // The shadow side of the default light is the right; a highlight on white
    // would not show.
    let changed = |d: &Document| (66..72).any(|x| at(d, x, 50) != WHITE);
    assert!(changed(&make(BevelStyle::Outer)));
    assert!(changed(&make(BevelStyle::Emboss)));
    assert!(!changed(&make(BevelStyle::Inner)));
}

#[test]
fn overlays_recolour_and_survive_a_faded_fill() {
    let mut doc = styled(LayerEffects {
        color_overlay: vec![ColorOverlay {
            color: GREEN,
            ..ColorOverlay::default()
        }],
        ..Default::default()
    });
    assert_eq!(at(&doc, 50, 50), GREEN);
    assert_eq!(at(&doc, 20, 20), WHITE);
    let id = doc.root()[1];
    doc.layer_mut(id).unwrap().props.advanced.fill = 0.0;
    assert_eq!(at(&doc, 50, 50), GREEN, "overlays ignore the fill opacity");
}

#[test]
fn gradient_overlays_and_gradient_strokes_follow_the_layer() {
    let ramp = ColorRamp::two([0, 0, 0, 255], [255, 255, 255, 255]);
    let across = GradientFill {
        ramp,
        angle: 0.0,
        ..GradientFill::default()
    };
    let doc = styled(LayerEffects {
        gradient_overlay: vec![GradientOverlay {
            gradient: across.clone(),
            ..GradientOverlay::default()
        }],
        stroke: vec![Outline {
            fill: StrokeFill::Gradient(across),
            size: 4.0,
            ..Outline::default()
        }],
        ..Default::default()
    });
    assert!(light(at(&doc, 36, 50)) < 90 && light(at(&doc, 63, 50)) > 650);
    let (left, right) = (at(&doc, 33, 50), at(&doc, 66, 50));
    assert!(light(left) < light(right), "stroke {left:?} to {right:?}");
}
