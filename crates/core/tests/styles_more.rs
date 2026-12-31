//! Layer styles drawn with known pixel values: overlays, copies, light,
//! groups and tile seams.

#![allow(clippy::unwrap_used)]

mod support_styles;

use photogon_core::composite::{dirty_tiles, render_display, render_tiles};
use photogon_core::doc::*;
use photogon_core::fill::{Builtin, PatternFill, PatternRef};
use photogon_core::{Document, IRect, Layer, LayerKind};
use support_styles::*;

#[test]
fn patterns_tile_across_the_layer() {
    let fill = PatternFill {
        pattern: PatternRef::Builtin(Builtin::Checker),
        ..PatternFill::default()
    };
    let doc = styled(LayerEffects {
        pattern_overlay: Some(PatternOverlay {
            pattern: fill,
            ..PatternOverlay::default()
        }),
        ..Default::default()
    });
    let mut seen: Vec<[u8; 4]> = (36..64).map(|x| at(&doc, x, 50)).collect();
    seen.sort_unstable();
    seen.dedup();
    assert!(seen.len() >= 2, "{seen:?}");
}

#[test]
fn several_copies_stack_with_the_first_on_top() {
    let over = |color| ColorOverlay {
        color,
        ..ColorOverlay::default()
    };
    let doc = styled(LayerEffects {
        color_overlay: vec![over(GREEN), over([0, 0, 255, 255])],
        ..Default::default()
    });
    assert_eq!(at(&doc, 50, 50), GREEN);
    let shadow = |angle| Shadow {
        global_light: false,
        angle,
        distance: 12.0,
        size: 0.0,
        opacity: 1.0,
        ..normal_shadow()
    };
    let doc = styled(LayerEffects {
        drop_shadow: vec![shadow(0.0), shadow(180.0)],
        ..Default::default()
    });
    assert_eq!(at(&doc, 40, 50), RED);
    assert_eq!(at(&doc, 70, 50)[..3], [0, 0, 0], "cast right");
    assert_eq!(at(&doc, 30, 50)[..3], [0, 0, 0], "cast left");
}

#[test]
fn global_light_follows_the_document_and_local_angles_do_not() {
    let shadow = |global| Shadow {
        global_light: global,
        angle: 180.0,
        distance: 10.0,
        size: 0.0,
        opacity: 1.0,
        ..normal_shadow()
    };
    for (global, moves) in [(true, true), (false, false)] {
        let mut doc = styled(LayerEffects {
            drop_shadow: vec![shadow(global)],
            ..Default::default()
        });
        let before = at(&doc, 68, 50);
        doc.extras.light.angle = 0.0;
        assert_eq!(at(&doc, 68, 50) != before, moves, "global {global}");
    }
}

#[test]
fn switched_off_effects_draw_nothing() {
    let mut fx = LayerEffects {
        drop_shadow: vec![Shadow::default()],
        bevel: Some(Bevel::default()),
        color_overlay: vec![ColorOverlay::default()],
        ..Default::default()
    };
    fx.set_enabled(false);
    assert!(!fx.any_enabled());
    let doc = styled(fx);
    let flat = render_display(&doc, doc.canvas());
    assert_eq!(flat, render_display(&plain(), doc.canvas()));
}

#[test]
fn spread_contour_and_noise_change_a_shadow() {
    let render = |s: Shadow| {
        let doc = styled(LayerEffects {
            drop_shadow: vec![s],
            ..Default::default()
        });
        render_display(&doc, doc.canvas())
    };
    let base = Shadow {
        size: 8.0,
        distance: 6.0,
        ..normal_shadow()
    };
    let dark = |px: &[[u8; 4]]| px.iter().map(|&p| 765 - light(p)).sum::<i32>();
    let plain = render(base.clone());
    let wider = render(Shadow {
        spread: 100.0,
        ..base.clone()
    });
    assert!(dark(&wider) > dark(&plain), "spread grows the shadow");
    let cone = render(Shadow {
        contour: Contour::preset(1),
        ..base.clone()
    });
    assert_ne!(cone, plain);
    let grainy = Shadow {
        noise: 60.0,
        ..base
    };
    assert_eq!(
        render(grainy.clone()),
        render(grainy.clone()),
        "stable grain"
    );
    assert_ne!(render(grainy), plain);
}

#[test]
fn a_group_can_have_a_style() {
    let mut doc = plain();
    let id = doc.root()[1];
    let group = doc.group_layer(id).unwrap();
    assert!(matches!(
        doc.layer(group).unwrap().props.kind,
        LayerKind::Group { .. }
    ));
    assert_eq!(at(&doc, 66, 66), WHITE);
    doc.layer_mut(group).unwrap().props.effects.drop_shadow = vec![Shadow {
        global_light: false,
        angle: 135.0,
        distance: 4.0,
        size: 0.0,
        opacity: 1.0,
        color: [0, 0, 0, 255],
        ..normal_shadow()
    }];
    assert_eq!(at(&doc, 66, 66)[..3], [0, 0, 0]);
    assert_eq!(at(&doc, 50, 50), RED);
}

#[test]
fn tiles_meet_without_seams_when_effects_cross_them() {
    let mut doc = Document::new(600, 300, Some([240, 240, 240, 255]));
    let mut layer = Layer::raster(doc.allocate_id(), "Wide");
    let rect = IRect::new(200, 60, 200, 160);
    layer.write_canvas8(rect, &vec![RED; rect.area()]);
    layer.props.effects = LayerEffects {
        drop_shadow: vec![Shadow::default()],
        inner_shadow: vec![Shadow::inner()],
        inner_glow: Some(Glow::inner()),
        satin: Some(Satin::default()),
        bevel: Some(Bevel::default()),
        gradient_overlay: vec![GradientOverlay::default()],
        stroke: vec![Outline::default()],
        ..Default::default()
    };
    doc.insert_top(layer);
    let whole = render_display(&doc, doc.canvas());
    let mut stitched = vec![[0u8; 4]; whole.len()];
    for tile in render_tiles(&doc, &dirty_tiles(None, &doc)) {
        for (i, p) in tile.pixels.iter().enumerate() {
            let (x, y) = (
                tile.rect.x + i as i32 % tile.rect.w,
                tile.rect.y + i as i32 / tile.rect.w,
            );
            stitched[(y * 600 + x) as usize] = *p;
        }
    }
    assert_eq!(whole, stitched);
}

#[test]
fn the_valley_between_two_outer_bevels_is_as_dark_as_its_sides() {
    // Two squares side by side, lit from above: both slopes that meet between
    // them lie in half shadow, and so does the line where they meet.
    let mut doc = Document::new(120, 60, Some([200, 200, 200, 255]));
    let mut layer = Layer::raster(doc.allocate_id(), "two");
    for y in 5..55 {
        for x in (20..50).chain(65..95) {
            layer.pixels.set8(x, y, [255, 0, 0, 255]);
        }
    }
    layer.props.effects.bevel = Some(Bevel {
        style: BevelStyle::Outer,
        technique: BevelTechnique::ChiselHard,
        size: 14.0,
        depth: 300.0,
        soften: 0.0,
        angle: 90.0,
        altitude: 30.0,
        global_light: false,
        ..Bevel::default()
    });
    doc.insert_above_active(layer);
    let row: Vec<u8> = (52..63).map(|x| at(&doc, x, 30)[0]).collect();
    let (least, most) = (row.iter().min().unwrap(), row.iter().max().unwrap());
    assert!(*most < 190 && most - least < 12, "{row:?}");
}
