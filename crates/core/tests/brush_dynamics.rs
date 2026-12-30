//! The brush engine: scatter, texture, dual brush, jitter, colour, airbrush
//! and blend modes.

mod support_brush;

use photogon_core::blend::BlendMode;
use photogon_core::composite::flatten;
use photogon_core::paint::{
    BrushSettings, Control, Dual, Scatter, Stroke, StrokeKit, StrokeMode, Texture,
};
use support_brush::*;

const LINE: [(f32, f32); 2] = [(10.0, 40.0), (110.0, 40.0)];

#[test]
fn scatter_spreads_dabs_away_from_the_path() {
    let (mut plain, id) = page();
    draw(&mut plain, id, brush(6.0), &LINE);
    let (mut spread, id2) = page();
    let b = BrushSettings {
        scatter: Scatter {
            amount: 3.0,
            both_axes: false,
            count: 2,
            ..Scatter::default()
        },
        ..brush(6.0)
    };
    draw(&mut spread, id2, b, &LINE);
    let (top, bottom) = band(&spread, 20, 100);
    let (ptop, pbottom) = band(&plain, 20, 100);
    assert!(bottom - top > (pbottom - ptop) + 10, "{top}..{bottom}");
}

#[test]
fn the_same_seed_repeats_a_stroke_and_another_seed_changes_it() {
    let run = |seed: u32| {
        let (mut doc, id) = page();
        let mut b = BrushSettings {
            scatter: Scatter {
                amount: 2.0,
                both_axes: true,
                count: 2,
                ..Scatter::default()
            },
            ..brush(5.0)
        };
        b.dynamics.size_jitter = 0.5;
        b.seed = seed;
        draw(&mut doc, id, b, &LINE);
        flatten(&doc)
    };
    assert_eq!(run(5), run(5));
    assert_ne!(run(5), run(6));
}

#[test]
fn texture_breaks_the_paint_up_and_zero_depth_does_not() {
    let paint = |depth: f32| {
        let (mut doc, id) = page();
        let b = BrushSettings {
            texture: Texture {
                enabled: true,
                depth,
                scale: 100.0,
                invert: false,
                ..Texture::default()
            },
            ..brush(30.0)
        };
        draw(&mut doc, id, b, &[(20.0, 40.0), (100.0, 40.0)]);
        doc
    };
    let solid = paint(0.0);
    assert_eq!(darkness(&solid, 60, 40), 255);
    let rough = paint(1.0);
    let values: Vec<u8> = (30..90).map(|x| darkness(&rough, x, 40)).collect();
    let (lo, hi) = (values.iter().min().unwrap(), values.iter().max().unwrap());
    assert!(hi - lo > 80, "texture varies the paint: {lo}..{hi}");
}

#[test]
fn a_dual_brush_only_paints_where_both_tips_do() {
    let plain = {
        let (mut doc, id) = page();
        draw(&mut doc, id, brush(30.0), &LINE);
        dark_pixels(&doc, 100)
    };
    let (mut doc, id) = page();
    let b = BrushSettings {
        dual: Dual {
            enabled: true,
            size: 6.0,
            spacing: 1.5,
            hardness: 1.0,
            scatter: 1.5,
            count: 1,
            ..Dual::default()
        },
        ..brush(30.0)
    };
    draw(&mut doc, id, b, &LINE);
    let dual = dark_pixels(&doc, 100);
    assert!(dual > 100, "something is painted");
    assert!(dual < plain * 7 / 10, "{dual} against {plain}");
}

#[test]
fn colour_dynamics_vary_the_colour_dab_to_dab() {
    let (mut doc, id) = page();
    let mut b = BrushSettings {
        spacing: 1.0,
        ..brush(8.0)
    };
    b.colour.hue = 1.0;
    b.colour.brightness = 0.3;
    let kit = StrokeKit {
        background: [255, 255, 0, 255],
        ..StrokeKit::default()
    };
    draw_with(
        &mut doc,
        id,
        b,
        kit,
        StrokeMode::Paint([200, 30, 30, 255]),
        &LINE,
    );
    let mut hues = std::collections::HashSet::new();
    for x in (15..105).step_by(8) {
        let p = pixel(&doc, x, 40);
        hues.insert((p[0] / 40, p[1] / 40, p[2] / 40));
    }
    assert!(hues.len() >= 4, "{} distinct colors", hues.len());
}

#[test]
fn an_airbrush_builds_up_while_held_and_a_plain_brush_does_not() {
    let held = |build_up: bool| {
        let (mut doc, id) = page();
        let b = BrushSettings {
            hardness: 0.0,
            flow: 0.1,
            build_up,
            ..brush(30.0)
        };
        let mut s = Stroke::begin(
            &mut doc,
            id,
            StrokeMode::Paint([0, 0, 0, 255]),
            b,
            (60.0, 40.0),
        )
        .unwrap();
        let first = darkness(&doc, 60, 40);
        for _ in 0..10 {
            s.hold(&mut doc, 0.1);
        }
        (first, darkness(&doc, 60, 40))
    };
    let (a0, a1) = held(true);
    assert!(a1 > a0 + 60, "airbrush {a0} to {a1}");
    let (b0, b1) = held(false);
    assert_eq!(b0, b1, "no build-up unless asked for");
}

#[test]
fn paint_blend_modes_work_like_layer_blend_modes() {
    let (mut doc, id) = page();
    let mut b = brush(20.0);
    b.blend = BlendMode::Multiply;
    draw_with(
        &mut doc,
        id,
        b,
        StrokeKit::default(),
        StrokeMode::Paint([128, 128, 255, 255]),
        &[(60.0, 40.0)],
    );
    let p = pixel(&doc, 60, 40);
    // Multiply over white leaves the colour, and a second pass darkens it.
    assert_eq!(p, [128, 128, 255, 255]);
    draw_with(
        &mut doc,
        id,
        b,
        StrokeKit::default(),
        StrokeMode::Paint([128, 128, 255, 255]),
        &[(60.0, 40.0)],
    );
    assert!(pixel(&doc, 60, 40)[0] < 80);
}

#[test]
fn pressure_and_fade_shrink_the_brush() {
    let width_at = |doc: &photogon_core::Document, x: i32| {
        (0..H).filter(|&y| darkness(doc, x, y) > 100).count()
    };
    let (mut doc, id) = page();
    let mut b = brush(24.0);
    b.dynamics.size = Control::Fade;
    b.dynamics.size_min = 0.1;
    b.dynamics.fade_steps = 60.0;
    draw(&mut doc, id, b, &LINE);
    assert!(
        width_at(&doc, 20) > width_at(&doc, 100) + 8,
        "{} then {}",
        width_at(&doc, 20),
        width_at(&doc, 100)
    );

    let (mut doc, id) = page();
    let mut b = brush(24.0);
    b.dynamics.size = Control::Pressure;
    let mut s = Stroke::begin(
        &mut doc,
        id,
        StrokeMode::Paint([0, 0, 0, 255]),
        b,
        (10.0, 40.0),
    )
    .unwrap();
    s.line_to_pressed(&mut doc, (50.0, 40.0), 1.0);
    s.line_to_pressed(&mut doc, (100.0, 40.0), 0.2);
    assert!(width_at(&doc, 40) > width_at(&doc, 95) + 8);
}
