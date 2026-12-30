//! Locks, links, align and distribute, merging, stamping and the layer clipboard.

#![allow(clippy::unwrap_used)]

use photogon_core::composite::render_display as render;
use photogon_core::doc::{Align, Distribute};
use photogon_core::paint::{can_paint, fill::FloodSettings};
use photogon_core::select::{self, SelectOp, pixels};
use photogon_core::{Document, IRect, Layer, LayerId};

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn blank() -> Document {
    Document::new(200, 200, None)
}

fn square(doc: &mut Document, rect: IRect, color: [u8; 4]) -> LayerId {
    let mut layer = Layer::raster(doc.allocate_id(), "Square");
    layer.write_canvas8(rect, &vec![color; rect.area()]);
    doc.insert_above_active(layer)
}

fn at(doc: &Document, x: i32, y: i32) -> [u8; 4] {
    render(doc, IRect::new(x, y, 1, 1))[0]
}

fn select_rect(doc: &mut Document, r: IRect) {
    let shape = select::rectangle(r, doc.canvas());
    select::apply(doc, shape, SelectOp::Replace, 0.0);
}

#[test]
fn align_and_distribute_move_whole_layers() {
    let mut d = blank();
    let a = square(&mut d, IRect::new(10, 10, 20, 20), RED);
    let b = square(&mut d, IRect::new(60, 40, 10, 10), RED);
    let c = square(&mut d, IRect::new(150, 80, 30, 30), RED);
    assert!(d.align_layers(&[a, b, c], Align::Left, None));
    assert_eq!(d.content_bounds(b).x, 10);
    assert_eq!(d.content_bounds(c).x, 10);
    assert!(d.align_layers(&[a, b, c], Align::Bottom, None));
    assert_eq!(d.content_bounds(a).bottom(), 110);
    // Spread out again, then space the middle one evenly.
    d.translate_layer(c, 120, 0);
    d.translate_layer(b, 30, 0);
    assert!(d.distribute_layers(&[a, b, c], Distribute::HSpacing));
    let (ba, bb, bc) = (
        d.content_bounds(a),
        d.content_bounds(b),
        d.content_bounds(c),
    );
    assert_eq!(bb.x - ba.right(), bc.x - bb.right());
    assert!(!d.distribute_layers(&[a, b], Distribute::HCenters));
}

#[test]
fn position_lock_stops_alignment() {
    let mut d = blank();
    let a = square(&mut d, IRect::new(10, 10, 20, 20), RED);
    let b = square(&mut d, IRect::new(90, 10, 20, 20), RED);
    d.layer_mut(b).unwrap().props.locks.position = true;
    assert!(d.align_layers(&[a, b], Align::Right, None));
    assert_eq!(d.content_bounds(b).x, 90);
    assert_eq!(d.content_bounds(a).right(), 110);
}

#[test]
fn links_group_layers_without_repeats() {
    let mut d = blank();
    let a = square(&mut d, IRect::new(0, 0, 5, 5), RED);
    let b = square(&mut d, IRect::new(10, 0, 5, 5), RED);
    let c = square(&mut d, IRect::new(20, 0, 5, 5), RED);
    assert!(!d.link_layers(&[a]));
    assert!(d.link_layers(&[a, b]));
    let mut all = d.with_links(&[a]);
    all.sort();
    assert_eq!(all, vec![a, b]);
    assert_eq!(d.with_links(&[c]), vec![c]);
    assert!(d.unlink_layers(&[a]));
    assert_eq!(d.with_links(&[a]), vec![a]);
}

#[test]
fn pixel_lock_blocks_every_pixel_edit() {
    let mut d = blank();
    let a = square(&mut d, IRect::new(0, 0, 50, 50), RED);
    assert!(can_paint(&d, a));
    d.layer_mut(a).unwrap().props.locks.pixels = true;
    assert!(!can_paint(&d, a));
    assert!(!pixels::fill(&mut d, a, BLUE));
    assert!(!photogon_core::paint::fill::bucket(
        &mut d,
        a,
        (5, 5),
        BLUE,
        1.0,
        FloodSettings::default()
    ));
    assert_eq!(at(&d, 5, 5), RED);
}

#[test]
fn transparency_lock_keeps_coverage() {
    let mut d = blank();
    let a = square(&mut d, IRect::new(0, 0, 20, 20), RED);
    d.layer_mut(a).unwrap().props.locks.transparency = true;
    // Filling the whole canvas only recolours what is already there.
    assert!(pixels::fill(&mut d, a, BLUE));
    assert_eq!(at(&d, 5, 5), BLUE);
    assert_eq!(at(&d, 100, 100), CLEAR);
    // Clearing cannot make anything transparent.
    select_rect(&mut d, IRect::new(0, 0, 10, 10));
    assert!(pixels::clear(&mut d, a));
    assert_eq!(at(&d, 5, 5)[3], 255);
}

#[test]
fn merge_selected_replaces_layers_with_one() {
    let mut d = blank();
    let a = square(&mut d, IRect::new(0, 0, 40, 40), RED);
    let b = square(&mut d, IRect::new(20, 20, 40, 40), BLUE);
    let c = square(&mut d, IRect::new(150, 150, 10, 10), RED);
    let before = d.layer_count();
    let merged = d.merge_layers(&[b, a]).unwrap();
    assert_eq!(d.layer_count(), before - 1);
    assert!(d.layer(a).is_none() && d.layer(b).is_none());
    assert_eq!(at(&d, 10, 10), RED);
    assert_eq!(at(&d, 30, 30), BLUE);
    assert_eq!(d.active, Some(merged));
    assert!(d.layer(c).is_some());
    assert!(d.merge_layers(&[merged]).is_none());
}

#[test]
fn merge_visible_leaves_hidden_layers_alone() {
    let mut d = blank();
    let a = square(&mut d, IRect::new(0, 0, 40, 40), RED);
    let hidden = square(&mut d, IRect::new(0, 0, 40, 40), BLUE);
    d.layer_mut(hidden).unwrap().props.visible = false;
    let c = square(&mut d, IRect::new(100, 100, 10, 10), RED);
    let merged = d.merge_visible().unwrap();
    assert!(d.layer(hidden).is_some());
    assert!(d.layer(a).is_none() && d.layer(c).is_none());
    assert_eq!(at(&d, 5, 5), RED);
    assert_eq!(at(&d, 105, 105), RED);
    assert_eq!(d.layer(merged).unwrap().props.name, "Square");
}

#[test]
fn stamp_visible_adds_a_layer_and_changes_nothing_else() {
    let mut d = blank();
    let a = square(&mut d, IRect::new(0, 0, 40, 40), RED);
    let b = square(&mut d, IRect::new(20, 20, 40, 40), BLUE);
    let stamp = d.stamp_visible().unwrap();
    assert_eq!(d.layer_count(), 4, "Layer 1, two squares and the stamp");
    assert!(d.layer(a).is_some() && d.layer(b).is_some());
    assert_eq!(d.root().last(), Some(&stamp));
    let layer = d.layer(stamp).unwrap();
    assert_eq!(layer.read_canvas8(IRect::new(10, 10, 1, 1))[0], RED);
    assert_eq!(layer.read_canvas8(IRect::new(30, 30, 1, 1))[0], BLUE);
    assert!(d.stamp_layers(&[]).is_none());
}

#[test]
fn layer_via_copy_and_cut_use_the_selection() {
    let mut d = blank();
    let a = square(&mut d, IRect::new(0, 0, 40, 40), RED);
    assert!(d.layer_via_selection(a, false).is_none());
    select_rect(&mut d, IRect::new(10, 10, 10, 10));
    let copy = d.layer_via_selection(a, false).unwrap();
    assert_eq!(at(&d, 15, 15), RED);
    assert_eq!(
        d.layer(copy).unwrap().pixel_bounds(),
        IRect::new(10, 10, 10, 10)
    );
    let cut = d.layer_via_selection(a, true).unwrap();
    assert_eq!(
        d.layer(a).unwrap().read_canvas8(IRect::new(15, 15, 1, 1))[0][3],
        0
    );
    assert_eq!(
        d.layer(a).unwrap().read_canvas8(IRect::new(2, 2, 1, 1))[0],
        RED
    );
    assert!(d.layer(cut).is_some());
    d.layer_mut(a).unwrap().props.locks.pixels = true;
    assert!(d.layer_via_selection(a, true).is_none());
}

#[test]
fn layer_clipboard_carries_masks_links_and_names() {
    let mut source = blank();
    let a = square(&mut source, IRect::new(0, 0, 30, 30), RED);
    let b = square(&mut source, IRect::new(40, 0, 30, 30), BLUE);
    photogon_core::doc::add_mask(&mut source, a, photogon_core::doc::MaskStart::HideAll);
    source.layer_mut(a).unwrap().props.name = "Keep me".into();
    source.link_layers(&[a, b]);
    let clip = source.copy_layers(&[b, a]).unwrap();
    assert_eq!(clip.len(), 2);

    let mut target = Document::new(300, 300, Some([255; 4]));
    let background = target.active.unwrap();
    let ids = target.paste_layers(&clip);
    assert_eq!(ids.len(), 2);
    assert_eq!(target.layer_count(), 3);
    assert!(!ids.contains(&background), "pasted ids never clash");
    let first = target.layer(ids[0]).unwrap();
    assert_eq!(first.props.name, "Keep me");
    assert!(first.mask.is_some());
    let link = first.props.link;
    assert_ne!(link, 0);
    assert_eq!(target.layer(ids[1]).unwrap().props.link, link);
    assert_eq!(target.active, Some(ids[1]));
    // Pasting twice never shares a link between the two pastes.
    let again = target.paste_layers(&clip);
    assert_ne!(target.layer(again[0]).unwrap().props.link, link);
}

#[test]
fn moving_selected_pixels_leaves_a_hole_and_carries_the_selection() {
    let mut d = blank();
    let a = square(&mut d, IRect::new(0, 0, 40, 40), RED);
    select_rect(&mut d, IRect::new(10, 10, 10, 10));
    let moved = select::move_selected(&d, a, 50, 0, false).unwrap();
    assert_eq!(at(&moved, 15, 15)[3], 0, "left a hole");
    assert_eq!(at(&moved, 2, 2), RED, "the rest stays");
    assert_eq!(at(&moved, 65, 15), RED, "the pixels arrived");
    let sel = moved.selection.as_ref().unwrap();
    assert_eq!(sel.get(65, 15), 255);
    assert_eq!(sel.get(15, 15), 0);
    // Copying keeps the original; the source document is never touched.
    let copied = select::move_selected(&d, a, 50, 0, true).unwrap();
    assert_eq!(at(&copied, 15, 15), RED);
    assert_eq!(at(&copied, 65, 15), RED);
    assert_eq!(at(&d, 65, 15)[3], 0);
    // Locks refuse it.
    d.layer_mut(a).unwrap().props.locks.pixels = true;
    assert!(select::move_selected(&d, a, 5, 5, false).is_none());
}
