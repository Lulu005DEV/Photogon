//! Filters on masks, project files, and the Quick Mask and mask overlays.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::doc::{MaskStart, add_mask};
use photogon_core::tile::Plane;
use photogon_core::{Document, IRect, Layer, LayerId};

/// White background plus a red 40 x 40 layer with a mask: left half hidden.
fn masked() -> (Document, LayerId) {
    let mut doc = Document::new(64, 64, Some(WHITE));
    let rect = IRect::new(8, 8, 40, 40);
    let mut layer = Layer::raster(doc.allocate_id(), "Red");
    layer.write_canvas8(rect, &vec![[255, 0, 0, 255]; rect.area()]);
    let id = doc.insert_top(layer);
    assert!(add_mask(&mut doc, id, MaskStart::RevealAll));
    let layer = doc.layer_mut(id).unwrap();
    let mut plane = Plane::new(255);
    plane.write_rect(IRect::new(0, 0, 28, 64), &vec![0; 28 * 64]);
    layer.mask = Some(plane);
    (doc, id)
}

fn cover(doc: &Document, id: LayerId, x: i32, y: i32) -> u8 {
    doc.layer(id)
        .unwrap()
        .mask_on(None, IRect::new(x, y, 1, 1))
        .unwrap()[0]
}

use photogon_core::adjust::{self, Adjustment};
use photogon_core::filter::{self, Filter};
use photogon_core::io::project;
use photogon_core::paint::through_mask;
use photogon_core::select::{self, SelectOp};

#[test]
fn adjustments_and_filters_run_on_a_mask() {
    let (mut doc, id) = masked();
    assert!(through_mask(&mut doc, id, |d, l| adjust::apply_to_layer(
        d,
        l,
        &Adjustment::Invert
    )));
    assert_eq!(
        (cover(&doc, id, 10, 30), cover(&doc, id, 40, 30)),
        (255, 0),
        "inverted"
    );
    // The layer's own pixels were not touched.
    assert_eq!(doc.layer(id).unwrap().pixel8(30, 30), [255, 0, 0, 255]);
    assert!(through_mask(&mut doc, id, |d, l| filter::apply_to_layer(
        d,
        l,
        Filter::GaussianBlur { radius: 4.0 }
    )));
    let edge = cover(&doc, id, 28, 30);
    assert!(
        (60..=195).contains(&edge) && edge != 0 && edge != 255,
        "a soft edge, got {edge}"
    );
}

#[test]
fn a_selection_limits_what_runs_on_a_mask() {
    let (mut doc, id) = masked();
    let shape = select::rectangle(IRect::new(0, 0, 64, 32), doc.canvas());
    select::apply(&mut doc, shape, SelectOp::Replace, 0.0);
    assert!(through_mask(&mut doc, id, |d, l| adjust::apply_to_layer(
        d,
        l,
        &Adjustment::Invert
    )));
    assert_eq!(
        (cover(&doc, id, 10, 10), cover(&doc, id, 10, 50)),
        (255, 0),
        "only the top half"
    );
    assert!(!through_mask(
        &mut Document::new(8, 8, None),
        LayerId(99),
        |_, _| true
    ));
}

#[test]
fn mask_controls_are_kept_in_project_files() {
    let (mut doc, id) = masked();
    {
        let props = &mut doc.layer_mut(id).unwrap().props;
        props.mask_density = 0.4;
        props.mask_feather = 7.0;
        props.mask_unlinked = true;
    }
    let bytes = project::to_bytes(&doc).unwrap();
    let back = project::from_bytes(&bytes).unwrap().doc;
    let layer = back.layers().find(|l| l.props.name == "Red").unwrap();
    assert_eq!(
        (
            layer.props.mask_density,
            layer.props.mask_feather,
            layer.props.mask_unlinked
        ),
        (0.4, 7.0, true)
    );
}

use photogon_core::cms::ViewAids;
use photogon_core::composite::{dirty_parts_for, render_parts};
use photogon_core::tile::TileCoord;

#[test]
fn quick_mask_and_mask_view_tint_what_is_left_out() {
    let (mut doc, id) = masked();
    let shape = select::rectangle(IRect::new(0, 0, 32, 64), doc.canvas());
    select::apply(&mut doc, shape, SelectOp::Replace, 0.0);
    let pixel = |aids: &ViewAids, x: usize, y: usize| {
        let first = TileCoord { x: 0, y: 0 };
        let tile = &render_parts(&doc, &[(first, first.rect())], None, aids)[0];
        tile.pixels[y * tile.rect.w as usize + x]
    };
    let off = ViewAids::default();
    assert_eq!(pixel(&off, 50, 4), [255, 255, 255, 255]);
    let quick = ViewAids {
        quick_mask: true,
        ..off
    };
    let red = pixel(&quick, 50, 4);
    assert!(
        red[0] > 240 && red[1] < 150 && red[1] > 100,
        "unselected is tinted red: {red:?}"
    );
    assert_eq!(
        pixel(&quick, 4, 4),
        [255, 255, 255, 255],
        "selected stays clear"
    );
    let view = ViewAids {
        mask_overlay: Some(id),
        ..off
    };
    let hidden = pixel(&view, 20, 30);
    assert!(hidden[1] < 150, "what the mask hides is tinted: {hidden:?}");
    assert_eq!(
        pixel(&view, 40, 30),
        [255, 0, 0, 255],
        "what it shows is untouched"
    );
}

#[test]
fn the_overlay_redraws_only_what_changed() {
    let (mut doc, id) = masked();
    let old = doc.clone();
    let aids = ViewAids {
        quick_mask: true,
        mask_overlay: None,
        ..ViewAids::default()
    };
    assert!(dirty_parts_for(Some(&old), &doc, &aids).is_empty());
    let mut wide = Document::new(640, 64, Some(WHITE));
    let first = select::rectangle(IRect::new(0, 0, 100, 64), wide.canvas());
    select::apply(&mut wide, first, SelectOp::Replace, 0.0);
    let before = wide.clone();
    let more = select::rectangle(IRect::new(300, 10, 20, 20), wide.canvas());
    select::apply(&mut wide, more, SelectOp::Add, 0.0);
    assert_eq!(
        dirty_parts_for(Some(&before), &wide, &aids).len(),
        1,
        "one tile of three"
    );
    assert!(
        dirty_parts_for(Some(&before), &wide, &ViewAids::default()).is_empty(),
        "off: a selection needs no redraw"
    );
    let none = Document::new(640, 64, Some(WHITE));
    assert_eq!(
        dirty_parts_for(Some(&none), &wide, &aids).len(),
        3,
        "a first selection tints everything else"
    );
    doc.layer_mut(id).unwrap().props.mask_density = 0.5;
    let on = ViewAids {
        quick_mask: false,
        mask_overlay: Some(id),
        ..ViewAids::default()
    };
    assert!(!dirty_parts_for(Some(&old), &doc, &on).is_empty());
}
