//! Advanced Blending options, and the newer parts of layer effects.

#![allow(clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::composite::render_display;
use photogon_core::doc::{
    Advanced, Bevel, BevelStyle, BevelTexture, ColorOverlay, Contour, LayerEffects, Outline, Shadow,
};
use photogon_core::{Document, IRect, Layer, Rgba8};

const GRAY: Rgba8 = [128, 128, 128, 255];

/// A gray 640 × 480 page with a 200 × 200 square of `color` at 200, 140.
fn page(color: Rgba8, effects: LayerEffects) -> Document {
    let mut doc = Document::new(640, 480, Some(GRAY));
    let mut layer = Layer::raster(doc.allocate_id(), "Square");
    layer.write_canvas8(IRect::new(200, 140, 200, 200), &vec![color; 200 * 200]);
    layer.props.effects = effects;
    doc.insert_top(layer);
    doc
}

fn at(doc: &Document, x: i32, y: i32) -> Rgba8 {
    render_display(doc, IRect::new(x, y, 1, 1))[0]
}

fn advanced(doc: &mut Document, change: impl FnOnce(&mut Advanced)) {
    change(&mut doc.active_layer_mut().unwrap().props.advanced);
}

fn overlay(color: Rgba8, blend: BlendMode) -> LayerEffects {
    LayerEffects {
        color_overlay: vec![ColorOverlay {
            color,
            blend,
            ..ColorOverlay::default()
        }],
        ..LayerEffects::default()
    }
}

#[test]
fn interior_effects_ignore_the_layers_mode_unless_grouped() {
    let mut doc = page([255; 4], overlay([200, 40, 40, 255], BlendMode::Normal));
    doc.active_layer_mut().unwrap().props.blend = BlendMode::Multiply;
    assert_eq!(at(&doc, 300, 240), [200, 40, 40, 255]);
    advanced(&mut doc, |a| a.interior_group = true);
    let [r, g, _, _] = at(&doc, 300, 240);
    assert!((98..=102).contains(&r) && (18..=22).contains(&g), "{r} {g}");
}

#[test]
fn fill_opacity_takes_grouped_effects_with_it() {
    let mut doc = page([255; 4], overlay([200, 40, 40, 255], BlendMode::Normal));
    advanced(&mut doc, |a| a.fill = 0.0);
    assert_eq!(at(&doc, 300, 240), [200, 40, 40, 255]);
    advanced(&mut doc, |a| a.interior_group = true);
    assert_eq!(at(&doc, 300, 240), GRAY);
}

#[test]
fn clipped_layers_can_blend_with_the_picture_themselves() {
    let mut doc = page([255; 4], LayerEffects::default());
    let base = doc.active.unwrap();
    doc.layer_mut(base).unwrap().props.blend = BlendMode::Multiply;
    let mut top = Layer::raster(doc.allocate_id(), "Clipped");
    top.write_canvas8(doc.canvas(), &vec![[0, 200, 0, 255]; 640 * 480]);
    top.props.clipped = true;
    doc.insert_top(top);
    // Together: green on white, multiplied into the gray.
    let [r, g, ..] = at(&doc, 300, 240);
    assert!(r == 0 && (98..=102).contains(&g), "{r} {g}");
    doc.layer_mut(base).unwrap().props.advanced.clipped_group = false;
    assert_eq!(at(&doc, 300, 240), [0, 200, 0, 255]);
    assert_eq!(at(&doc, 100, 240), GRAY, "still only inside the base");
}

#[test]
fn a_mask_shapes_the_effects_or_hides_them() {
    let effects = LayerEffects {
        stroke: vec![Outline {
            size: 10.0,
            color: [255, 0, 0, 255],
            ..Outline::default()
        }],
        ..LayerEffects::default()
    };
    let mut doc = page([0, 0, 255, 255], effects);
    let mut mask = photogon_core::Plane::new(0u8);
    (140..340).for_each(|y| (200..300).for_each(|x| mask.set(x, y, 255)));
    doc.active_layer_mut().unwrap().mask = Some(mask);
    // The stroke runs along the edge the mask makes.
    assert_eq!(at(&doc, 304, 240), [255, 0, 0, 255]);
    advanced(&mut doc, |a| a.mask_hides = true);
    assert_eq!(at(&doc, 304, 240), GRAY);
    assert_eq!(at(&doc, 295, 240), [0, 0, 255, 255]);
}

#[test]
fn without_transparency_shapes_an_overlay_fills_the_canvas() {
    let mut doc = page([255; 4], overlay([10, 60, 200, 255], BlendMode::Normal));
    assert_eq!(at(&doc, 20, 20), GRAY);
    advanced(&mut doc, |a| a.transparency_shapes = false);
    assert_eq!(at(&doc, 20, 20), [10, 60, 200, 255]);
}

#[test]
fn a_shadow_shows_through_a_faded_layer_only_when_asked() {
    let shadow = |knocked_out| LayerEffects {
        drop_shadow: vec![Shadow {
            blend: BlendMode::Normal,
            opacity: 1.0,
            distance: 0.0,
            size: 0.0,
            knocked_out,
            ..Shadow::default()
        }],
        ..LayerEffects::default()
    };
    // With its Fill turned down a layer still knocks out its whole shape.
    let mut doc = page([255; 4], shadow(true));
    advanced(&mut doc, |a| a.fill = 0.5);
    let knocked = at(&doc, 300, 240)[0];
    doc.active_layer_mut().unwrap().props.effects = shadow(false);
    let through = at(&doc, 300, 240)[0];
    assert!(through + 10 < knocked, "{through} {knocked}");
}

#[test]
fn anti_aliased_moves_a_contour_by_a_third_of_a_pixel() {
    let ring = |anti_alias| LayerEffects {
        drop_shadow: vec![Shadow {
            blend: BlendMode::Normal,
            opacity: 1.0,
            // Cast to the right, so that the jump falls beside the square.
            angle: 180.0,
            global_light: false,
            distance: 25.0,
            size: 40.0,
            contour: Contour::preset(8),
            anti_alias,
            ..Shadow::default()
        }],
        ..LayerEffects::default()
    };
    // Measured on files made with Photoshop: the contour is read a third of a
    // pixel further right and down, so the rings lie that much to the left.
    let row = |fx| {
        let doc = page([255; 4], fx);
        render_display(&doc, IRect::new(402, 240, 60, 1))
    };
    let (plain, moved) = (row(ring(false)), row(ring(true)));
    assert_ne!(plain, moved);
    let falls = |i: usize| f32::from(plain[i + 1][0]) - f32::from(plain[i][0]);
    let (mut seen, mut off) = (0, 0.0f32);
    for i in 1..58 {
        // Where the contour runs straight, a third of the way to the next.
        if (falls(i) - falls(i - 1)).abs() < 2.0 && falls(i).abs() > 3.0 {
            let want = f32::from(plain[i][0]) + falls(i) / 3.0;
            off = off.max((f32::from(moved[i][0]) - want).abs());
            seen += 1;
        }
    }
    assert!(seen > 3 && off < 2.5, "{seen} {off}");
}

#[test]
fn stroke_emboss_texture_and_gloss_all_change_the_bevel() {
    let bevel = |change: &dyn Fn(&mut Bevel)| {
        let mut b = Bevel {
            size: 12.0,
            ..Bevel::default()
        };
        change(&mut b);
        LayerEffects {
            bevel: Some(b),
            stroke: vec![Outline {
                size: 16.0,
                color: [120, 120, 120, 255],
                ..Outline::default()
            }],
            ..LayerEffects::default()
        }
    };
    let area = IRect::new(180, 120, 240, 240);
    let draw = |fx| render_display(&page([150, 150, 150, 255], fx), area);
    let plain = draw(bevel(&|_| {}));
    let stroke = draw(bevel(&|b| b.style = BevelStyle::Stroke));
    let index = |x: i32, y: i32| ((y - area.y) * area.w + x - area.x) as usize;
    // The light falls on the stroke at the left, and not inside the square.
    assert!(stroke[index(194, 240)][0] > 130);
    assert_eq!(stroke[index(206, 240)], [150, 150, 150, 255]);
    let textured = draw(bevel(&|b| b.texture = Some(BevelTexture::default())));
    let middle = |px: &[Rgba8]| {
        let v: Vec<u8> = (260..340).map(|x| px[index(x, 240)][0]).collect();
        v.iter().max().unwrap() - v.iter().min().unwrap()
    };
    assert_eq!(middle(&plain), 0);
    assert!(middle(&textured) > 10, "{}", middle(&textured));
    let gloss = draw(bevel(&|b| b.gloss = Contour::preset(6)));
    assert_ne!(gloss, plain);
    let shaped = draw(bevel(&|b| {
        b.contour = Contour::preset(1);
        b.contour_on = true;
        b.contour_range = 100.0;
    }));
    assert_ne!(shaped, plain);
}
