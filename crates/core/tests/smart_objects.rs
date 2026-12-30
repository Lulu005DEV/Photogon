//! Smart objects: a kept original, non-destructive resizing and filters.

#![allow(clippy::unwrap_used)]

use kurbo::Affine;
use photogon_core::color::WHITE;
use photogon_core::composite::render_display;
use photogon_core::doc::SmartFilter;
use photogon_core::filter::Filter;
use photogon_core::io::{project, psd};
use photogon_core::text::FontLibrary;
use photogon_core::transform::{Quality, free_transform};
use photogon_core::{Depth, Document, IRect, Layer, LayerId, LayerKind};

const BLACK: [u8; 4] = [0, 0, 0, 255];

/// A 1-pixel chessboard, the hardest picture for a resize to survive.
fn board() -> (Document, LayerId) {
    let mut doc = Document::new(64, 64, Some(WHITE));
    let rect = IRect::new(16, 16, 32, 32);
    let mut layer = Layer::raster(doc.allocate_id(), "Board");
    let px: Vec<_> = (0..rect.area())
        .map(|i| {
            let (x, y) = (i % 32, i / 32);
            if (x + y) % 2 == 0 { BLACK } else { WHITE }
        })
        .collect();
    layer.write_canvas8(rect, &px);
    let id = doc.insert_top(layer);
    (doc, id)
}

fn picture(doc: &Document) -> Vec<[u8; 4]> {
    render_display(doc, doc.canvas())
}

fn scale(doc: &mut Document, id: LayerId, factor: f64) {
    let mut fonts = FontLibrary::new(Vec::new());
    let c = (32.0, 32.0);
    let map = Affine::translate(c) * Affine::scale(factor) * Affine::translate((-c.0, -c.1));
    assert!(free_transform(doc, id, map, Quality::Final, &mut fonts));
}

fn mean(doc: &Document) -> f32 {
    let all = picture(doc);
    all.iter().map(|p| f32::from(p[0])).sum::<f32>() / all.len() as f32
}

#[test]
fn converting_changes_nothing_you_can_see() {
    let (mut doc, id) = board();
    let before = picture(&doc);
    assert!(doc.convert_to_smart(id));
    assert!(matches!(
        doc.layer(id).unwrap().props.kind,
        LayerKind::Smart(_)
    ));
    assert_eq!(picture(&doc), before);
    assert!(!doc.convert_to_smart(id), "already smart");
}

#[test]
fn a_smart_object_survives_shrinking_and_growing_a_raster_does_not() {
    let (mut smart, sid) = board();
    let (mut plain, pid) = board();
    smart.convert_to_smart(sid);
    let original = picture(&smart);
    for (doc, id) in [(&mut smart, sid), (&mut plain, pid)] {
        scale(doc, id, 0.5);
        scale(doc, id, 2.0);
    }
    assert_eq!(picture(&smart), original, "the original was kept");
    assert_ne!(picture(&plain), original, "pixels were thrown away");
}

#[test]
fn filters_are_switchable_and_removable() {
    let (mut doc, id) = board();
    doc.convert_to_smart(id);
    let sharp = picture(&doc);
    assert!(doc.add_smart_filter(id, Filter::GaussianBlur { radius: 2.0 }));
    let blurred = picture(&doc);
    assert_ne!(blurred, sharp);
    assert!(mean(&doc) > 0.0);

    doc.edit_smart_filters(id, |f| f[0].enabled = false);
    assert_eq!(picture(&doc), sharp, "switched off");
    doc.edit_smart_filters(id, |f| f[0].enabled = true);
    assert_eq!(picture(&doc), blurred);

    doc.edit_smart_filters(id, |f| f[0].opacity = 0.5);
    let half = picture(&doc);
    assert_ne!(half, blurred);
    assert_ne!(half, sharp);

    doc.edit_smart_filters(id, |f| f.clear());
    assert_eq!(picture(&doc), sharp, "removed");
}

#[test]
fn a_filter_keeps_following_the_transform() {
    let (mut doc, id) = board();
    doc.convert_to_smart(id);
    doc.add_smart_filter(id, Filter::GaussianBlur { radius: 1.0 });
    scale(&mut doc, id, 0.5);
    let LayerKind::Smart(spec) = &doc.layer(id).unwrap().props.kind else {
        panic!("not smart");
    };
    assert_eq!(spec.filters.len(), 1, "still there after the resize");
    assert!((spec.transform[0] - 0.5).abs() < 1e-6);
}

#[test]
fn moving_then_filtering_does_not_jump() {
    let (mut doc, id) = board();
    doc.convert_to_smart(id);
    doc.layer_mut(id).unwrap().props.offset = (5, 3);
    let moved = picture(&doc);
    doc.add_smart_filter(
        id,
        Filter::AddNoise {
            amount: 0.0,
            gaussian: false,
            monochrome: true,
        },
    );
    doc.edit_smart_filters(id, |f| f[0].enabled = false);
    assert_eq!(picture(&doc), moved);
}

#[test]
fn the_project_file_keeps_the_original_and_the_filters() {
    let (mut doc, id) = board();
    doc.convert_to_smart(id);
    doc.add_smart_filter(id, Filter::BoxBlur { radius: 1 });
    scale(&mut doc, id, 0.7);
    let back = project::from_bytes(&project::to_bytes(&doc).unwrap())
        .unwrap()
        .doc;
    assert_eq!(
        back.layer(id).unwrap().props.kind,
        doc.layer(id).unwrap().props.kind
    );
    assert_eq!(back.extras.sources.len(), 1);
    // The original is still there to redo a transform from.
    scale(&mut doc, id, 1.0 / 0.7);
    let mut again = back;
    scale(&mut again, id, 1.0 / 0.7);
    assert_eq!(picture(&again), picture(&doc));
}

#[test]
fn an_original_nothing_draws_is_not_saved() {
    let (mut doc, id) = board();
    doc.convert_to_smart(id);
    assert!(doc.rasterize_smart(id));
    assert_eq!(doc.unused_sources().len(), 1);
    let back = project::from_bytes(&project::to_bytes(&doc).unwrap())
        .unwrap()
        .doc;
    assert!(back.extras.sources.is_empty());
    assert_eq!(picture(&back), picture(&doc));
}

#[test]
fn a_psd_keeps_a_smart_object() {
    let (mut doc, id) = board();
    doc.convert_to_smart(id);
    let (bytes, warnings) = psd::to_bytes(&doc).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let back = psd::from_bytes(&bytes).unwrap().doc;
    assert_eq!(back.layers().filter(|l| back.is_smart(l.id)).count(), 1);
    assert_eq!(picture(&back), picture(&doc));
}

#[test]
fn the_original_follows_a_change_of_bit_depth() {
    let (mut doc, id) = board();
    doc.convert_to_smart(id);
    assert!(doc.set_depth(Depth::Sixteen));
    assert!(
        doc.extras
            .sources
            .iter()
            .all(|s| s.pixels.depth() == Depth::Sixteen)
    );
    doc.refresh_smart(id);
    let filter = SmartFilter::new(Filter::GaussianBlur { radius: 1.0 });
    assert!(doc.edit_smart_filters(id, |f| f.push(filter)));
}
