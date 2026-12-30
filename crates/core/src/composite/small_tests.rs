#![allow(clippy::unwrap_used)]

use super::*;
use crate::adjust::Adjustment;
use crate::blend::BlendMode;
use crate::depth::Depth;
use crate::doc::DropShadow;
use crate::mode::ModeRequest;

/// A smooth picture with a masked layer that has a shadow, in a group, and a
/// Brightness/Contrast layer over everything.
fn picture() -> Document {
    let mut doc = Document::new(1030, 770, Some([255, 255, 255, 255]));
    let back = doc.active.unwrap();
    doc.layer_mut(back)
        .unwrap()
        .pixels
        .update_rect(IRect::new(0, 0, 1030, 770), |x, y, _| {
            let (u, v) = (x as f32 / 1030.0, y as f32 / 770.0);
            [u, v, 0.5 + 0.4 * (u * 9.0).sin(), 1.0]
        });
    let mut top = Layer::new(doc.allocate_id(), "Top", LayerKind::Raster);
    top.props.offset = (37, 11);
    top.props.opacity = 0.7;
    top.props.blend = BlendMode::Multiply;
    top.props.effects.drop_shadow = vec![DropShadow {
        size: 24.0,
        distance: 16.0,
        ..DropShadow::default()
    }];
    top.pixels
        .update_rect(IRect::new(100, 100, 500, 400), |x, _, _| {
            [0.9, 0.6, x as f32 / 700.0, 1.0]
        });
    let mut mask = Plane::new(255);
    mask.write_rect(IRect::new(300, 0, 200, 700), &vec![0; 200 * 700]);
    top.mask = Some(mask);
    top.props.mask_feather = 12.0;
    doc.insert_above_active(top);
    let change = Adjustment::BrightnessContrast {
        brightness: 40,
        contrast: 20,
        legacy: false,
    };
    let kind = LayerKind::Adjustment(Box::new(change));
    let id = doc.allocate_id();
    doc.insert_above_active(Layer::new(id, "Brighter", kind));
    doc
}

/// The average and the largest (at hard edges) difference between the small picture and the
/// large one made small.
fn apart(doc: &Document, level: u8) -> (f32, f32) {
    let step = 1 << level;
    let large = super::super::render_display(doc, doc.canvas());
    let mut small = Small::default();
    let made = small.render(doc, level, &[doc.canvas()], None);
    let (mut sum, mut worst, mut count) = (0.0, 0.0_f32, 0.0);
    for tile in made {
        for (i, p) in tile.pixels.iter().enumerate() {
            let x = tile.rect.x + i as i32 % tile.rect.w;
            let y = tile.rect.y + i as i32 / tile.rect.w;
            let cell = IRect::new(x * step, y * step, step, step).intersect(doc.canvas());
            let mut mean = [0.0; 3];
            for yy in cell.y..cell.bottom() {
                for xx in cell.x..cell.right() {
                    let q = large[(yy * doc.width as i32 + xx) as usize];
                    (0..3).for_each(|c| mean[c] += f32::from(q[c]));
                }
            }
            for c in 0..3 {
                let d = (mean[c] / cell.area() as f32 - f32::from(p[c])).abs();
                (sum, worst, count) = (sum + d, worst.max(d), count + 1.0);
            }
        }
    }
    assert_eq!(
        count as i32,
        3 * ((1030 + step - 1) / step) * ((770 + step - 1) / step)
    );
    (sum / count, worst)
}

#[test]
fn a_small_picture_looks_like_the_large_one() {
    for level in [1, 2, 3] {
        let (mean, worst) = apart(&picture(), level);
        assert!(mean < 0.5 && worst < 20.0, "{level}: {mean} {worst}");
    }
}

#[test]
fn also_in_16_bits_and_with_inks() {
    let mut deep = picture();
    deep.set_depth(Depth::Sixteen);
    let (mean, worst) = apart(&deep, 2);
    assert!(mean < 0.5 && worst < 20.0, "{mean} {worst}");
    let mut inks = picture();
    inks.convert_mode(&ModeRequest::Cmyk).unwrap();
    let (mean, worst) = apart(&inks, 2);
    assert!(mean < 0.7 && worst < 20.0, "{mean} {worst}");
}

#[test]
fn layers_that_did_not_change_are_not_made_small_again() {
    let mut doc = picture();
    let mut small = Small::default();
    let before = small.document(&doc, 2);
    let id = doc.active.unwrap();
    let change = Adjustment::Invert;
    doc.layer_mut(id).unwrap().props.kind = LayerKind::Adjustment(Box::new(change));
    let after = small.document(&doc, 2);
    for (a, b) in before.layers().zip(after.layers()) {
        assert!(a.pixels.same_as(&b.pixels));
    }
    assert_ne!(
        before.layer(id).unwrap().props,
        after.layer(id).unwrap().props
    );
    assert!(small.document(&doc, 3).width < after.width);
}

#[test]
fn what_looks_around_is_left_to_the_large_picture() {
    let mut doc = picture();
    let aids = ViewAids::default();
    assert!(can_be_small(&doc, &aids));
    let quick = ViewAids {
        quick_mask: true,
        ..aids
    };
    assert!(!can_be_small(&doc, &quick));
    doc.convert_mode(&ModeRequest::Multichannel).unwrap();
    assert!(!can_be_small(&doc, &aids));
}
