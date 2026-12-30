//! Loading a stack, Auto-Align and Auto-Blend.

#![allow(clippy::unwrap_used)]

use photogon_core::composite::flatten;
use photogon_core::stacking::{
    BlendMethod, Projection, StackMode, auto_align, auto_blend, combine, into_one,
};
use photogon_core::text::FontLibrary;
use photogon_core::transform::{Quality, transform_layer};
use photogon_core::{Document, IRect, LayerId};

#[path = "common/scene.rs"]
mod made;

use made::{scene, view};

fn stack(views: Vec<Document>) -> (Document, Vec<LayerId>) {
    let named: Vec<(String, Document)> = views
        .into_iter()
        .enumerate()
        .map(|(n, d)| (format!("{n}.jpg"), d))
        .collect();
    let doc = combine(&named).unwrap();
    let ids = doc.root().to_vec();
    (doc, ids)
}

/// Mean difference of the shown picture from the scene, seen the way the
/// layer `like` shows it, over the solid pixels.
fn off(doc: &Document, light: f32, at: impl Fn(f32, f32) -> (f32, f32)) -> (f32, f32) {
    let px = flatten(doc);
    let (mut sum, mut worst, mut n) = (0.0f32, 0.0f32, 0.0f32);
    for (i, p) in px.iter().enumerate().filter(|(_, p)| p[3] == 255) {
        let (x, y) = (i as u32 % doc.width, i as u32 / doc.width);
        let (sx, sy) = at(x as f32 + 0.5, y as f32 + 0.5);
        let c = scene(sx, sy);
        let d: f32 = (0..3)
            .map(|k| (f32::from(p[k]) / 255.0 - c[k] * light).abs())
            .sum();
        (sum, worst, n) = (sum + d / 3.0, worst.max(d), n + 1.0);
    }
    (sum / n.max(1.0), worst)
}

#[test]
fn files_become_layers_with_the_first_on_top() {
    let small = view(600, 400, 1.0, |x, y| (x, y));
    let big = view(800, 500, 0.8, |x, y| (x, y));
    let (doc, ids) = stack(vec![small, big]);
    assert_eq!((doc.width, doc.height), (800, 500));
    let names: Vec<_> = ids
        .iter()
        .map(|&i| doc.layer(i).unwrap().props.name.clone())
        .collect();
    assert_eq!(names, ["1.jpg", "0.jpg"], "bottom first");
    assert!(doc.layers().all(|l| l.props.visible));
}

#[test]
fn a_stack_mode_takes_out_what_is_in_one_picture_only() {
    let mut views: Vec<Document> = (0..3).map(|_| view(600, 400, 1.0, |x, y| (x, y))).collect();
    let red = vec![[255, 0, 0, 255]; 100 * 100];
    for (n, v) in views.iter_mut().enumerate() {
        let rect = IRect::new(50 + n as i32 * 180, 100, 100, 100);
        v.active_layer_mut().unwrap().write_canvas8(rect, &red);
    }
    let (mut doc, ids) = stack(views);
    assert!(into_one(&mut doc, &ids, StackMode::Median, "Stack"));
    assert_eq!(doc.layer_count(), 1);
    assert!(doc.is_smart(doc.active.unwrap()));
    let (mean, _) = off(&doc, 1.0, |x, y| (x, y));
    assert!(mean < 0.02, "{mean}");
}

#[test]
fn a_shifted_picture_moves_back_by_whole_pixels() {
    let a = view(700, 500, 1.0, |x, y| (x, y));
    let b = view(700, 500, 0.85, |x, y| (x + 63.0, y - 41.0));
    let (mut doc, ids) = stack(vec![a, b]);
    let left = auto_align(
        &mut doc,
        &ids,
        Projection::Reposition,
        &mut FontLibrary::empty(),
    )
    .unwrap();
    assert!(left.is_empty(), "{left:?}");
    let place = |id| doc.layer(id).unwrap().pixel_bounds();
    let (low, top) = (place(ids[0]), place(ids[1]));
    assert_eq!((low.x - top.x, low.y - top.y), (63, -41));
    assert_eq!((doc.width, doc.height), (763, 541), "the canvas grows");
}

#[test]
fn a_turned_and_tilted_picture_is_brought_back() {
    let a = view(800, 600, 1.0, |x, y| (x, y));
    let tilt = |x: f32, y: f32| {
        let (sin, cos) = 0.12f32.sin_cos();
        let w = 1.0 + 0.00012 * x;
        (
            (1.05 * (x * cos - y * sin) + 150.0) / w,
            (1.05 * (x * sin + y * cos) - 60.0) / w,
        )
    };
    let b = view(800, 600, 1.0, tilt);
    let (mut doc, ids) = stack(vec![a, b]);
    // The first picture is the one to keep.
    doc.layer_mut(ids[1]).unwrap().props.locks.position = true;
    auto_align(&mut doc, &ids, Projection::Auto, &mut FontLibrary::empty()).unwrap();
    let kept = doc.layer(ids[1]).unwrap().pixel_bounds();
    assert_eq!((kept.w, kept.h), (800, 600));
    // Only the moved one is shown, and it lies on the scene as `a` sees it.
    doc.layer_mut(ids[1]).unwrap().props.visible = false;
    let (mean, _) = off(&doc, 1.0, |x, y| (x - kept.x as f32, y - kept.y as f32));
    assert!(mean < 0.03, "{mean}");
}

#[test]
fn pictures_with_nothing_in_common_say_so() {
    let a = view(600, 400, 1.0, |x, y| (x, y));
    let b = view(600, 400, 1.0, |x, y| (x + 5000.0, y + 9000.0));
    let (mut doc, ids) = stack(vec![a, b]);
    let before = doc.clone();
    let none = auto_align(&mut doc, &ids, Projection::Auto, &mut FontLibrary::empty());
    assert!(none.unwrap_err().to_string().contains("overlap"));
    assert_eq!((doc.width, doc.height), (before.width, before.height));
}

#[test]
fn a_panorama_has_no_holes_and_with_even_tones_no_edges() {
    let shifts = [0.0f32, 380.0, 760.0];
    let views: Vec<Document> = shifts
        .iter()
        .zip([1.0, 0.8, 1.1])
        .map(|(&s, light)| view(640, 480, light, move |x, y| (x + s, y)))
        .collect();
    let (mut doc, ids) = stack(views);
    auto_align(
        &mut doc,
        &ids,
        Projection::Reposition,
        &mut FontLibrary::empty(),
    )
    .unwrap();
    assert_eq!((doc.width, doc.height), (1400, 480));
    // How far the light jumps where one layer takes over from another, less
    // what the scene does there itself.
    let jump = |doc: &Document| {
        let px = flatten(doc);
        assert!(px.iter().all(|p| p[3] == 255), "no holes");
        let top: Vec<Vec<u8>> = ids[1..]
            .iter()
            .map(|&i| {
                let layer = doc.layer(i).unwrap();
                layer.mask_coverage(doc.canvas()).unwrap()
            })
            .collect();
        let (mut sum, mut n) = (0.0f32, 0.0f32);
        for i in (0..px.len()).filter(|i| (8..1390).contains(&(i % 1400))) {
            if !top.iter().any(|m| (m[i] > 127) != (m[i + 1] > 127)) {
                continue;
            }
            let side = |from: usize| -> f32 {
                let shown: f32 = (from..from + 5).map(|k| f32::from(px[k][1]) / 255.0).sum();
                let real: f32 = (from..from + 5)
                    .map(|k| scene((k % 1400) as f32 + 0.5, (k / 1400) as f32 + 0.5)[1])
                    .sum();
                shown / real
            };
            (sum, n) = (sum + (side(i + 4) - side(i - 7)).abs(), n + 1.0);
        }
        assert!(n > 400.0, "{n} places");
        sum / n
    };
    let mut plain = doc.clone();
    auto_blend(&mut plain, &ids, BlendMethod::Panorama, false).unwrap();
    auto_blend(&mut doc, &ids, BlendMethod::Panorama, true).unwrap();
    assert!(doc.layers().all(|l| l.mask.is_some()));
    let (rough, even) = (jump(&plain), jump(&doc));
    assert!(even < rough * 0.25, "{rough} to {even}");
}

#[test]
fn a_focus_stack_takes_the_sharp_part_of_each() {
    let sharp = view(700, 500, 1.0, |x, y| (x, y));
    let blurred = |left: bool| {
        let mut doc = sharp.clone();
        let id = doc.active.unwrap();
        let soft = photogon_core::filter::Filter::GaussianBlur { radius: 5.0 };
        photogon_core::filter::apply_to_layer(&mut doc, id, soft);
        // One half stays sharp.
        let half = IRect::new(if left { 0 } else { 350 }, 0, 350, 500);
        let keep = sharp.active_layer().unwrap().read_canvas(half);
        doc.active_layer_mut().unwrap().write_canvas(half, &keep);
        doc
    };
    let (mut doc, ids) = stack(vec![blurred(true), blurred(false)]);
    auto_blend(&mut doc, &ids, BlendMethod::Stack, false).unwrap();
    assert!(flatten(&doc).iter().all(|p| p[3] == 255));
    let (mean, _) = off(&doc, 1.0, |x, y| (x, y));
    let one = off(&blurred(true), 1.0, |x, y| (x, y)).0;
    assert!(mean < one * 0.4, "{one} to {mean}");
}

#[test]
fn a_layer_turned_by_hand_still_blends() {
    let views = vec![
        view(640, 480, 1.0, |x, y| (x, y)),
        view(640, 480, 1.0, |x, y| (x + 300.0, y)),
    ];
    let (mut doc, ids) = stack(views);
    let turn = kurbo::Affine::rotate_about(0.2, (320.0, 240.0));
    transform_layer(
        &mut doc,
        ids[0],
        turn,
        Quality::Final,
        &mut FontLibrary::empty(),
    );
    auto_blend(&mut doc, &ids, BlendMethod::Panorama, true).unwrap();
    let whole = flatten(&doc).iter().filter(|p| p[3] < 250).count();
    assert!(whole < 200, "{whole} pixels with holes");
}
