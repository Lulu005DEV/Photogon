//! 0.3 Phase 6: what Select and Mask leaves behind, and what it remembers.

#![allow(clippy::unwrap_used)]

mod common;

use common::refine::{RED, boxed, enter, ok, output, select_box};
use common::{frames, run, settle};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::refining::{Look, Output};
use photogon_core::{IRect, LayerKind};

#[test]
fn a_new_layer_is_cut_out_with_a_clean_edge() {
    let mut h = boxed();
    // One column wider than the box: the half-blue edge is in.
    select_box(&mut h, (199.0, 100.0), (441.0, 320.0));
    enter(&mut h);
    let s = h.state_mut().refining.as_mut().unwrap();
    s.edit_base(|base| {
        for y in 100..320 {
            base[y * 640 + 199] = 128;
            base[y * 640 + 440] = 128;
        }
    });
    settle(&mut h);
    h.get_by_label("Decontaminate Colors (basic)").click();
    frames(&mut h);
    output(&mut h, "New Layer");
    ok(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.rows().len(), 2);
    let layer = doc.active_layer().unwrap();
    assert!(layer.mask.is_none());
    let px = |x, y| {
        let (ox, oy) = layer.props.offset;
        layer.pixels.get8(x - ox, y - oy)
    };
    let edge = px(199, 200);
    assert!((120..=136).contains(&edge[3]), "{edge:?}");
    assert!(edge[0] > 190 && edge[2] < 45, "red, not violet: {edge:?}");
    assert_eq!((px(300, 200), px(100, 200)[3]), (RED, 0));
    let below = doc.layer(doc.rows()[1].id).unwrap();
    assert!(!below.props.visible, "the original is hidden");
    assert!(doc.selection.is_none());
}

#[test]
fn each_output_makes_what_it_says() {
    let mut h = boxed();
    select_box(&mut h, (200.0, 100.0), (440.0, 320.0));
    enter(&mut h);
    output(&mut h, "New Layer with Layer Mask");
    ok(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    let layer = doc.active_layer().unwrap();
    let mask = layer.mask.as_ref().unwrap();
    assert_eq!((mask.get(300, 200), mask.get(100, 200)), (255, 0));
    run(&mut h, Command::Undo);
    enter(&mut h);
    output(&mut h, "New Document with Layer Mask");
    ok(&mut h);
    assert_eq!(h.state().tabs.len(), 2);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.height, doc.rows().len()), (640, 420, 1));
    let layer = doc.active_layer().unwrap();
    assert!(layer.mask.is_some() && matches!(layer.props.kind, LayerKind::Raster));
    h.state_mut().switch_to(0);
    settle(&mut h);
    enter(&mut h);
    output(&mut h, "New Document");
    ok(&mut h);
    assert_eq!(h.state().tabs.len(), 3);
    let doc = &h.state().tab().unwrap().doc;
    let layer = doc.active_layer().unwrap();
    assert_eq!(layer.pixel_bounds(), IRect::new(200, 100, 240, 220));
    assert!(layer.mask.is_none());
}

#[test]
fn settings_are_remembered_only_when_ticked() {
    let mut h = boxed();
    for keep in [false, true] {
        enter(&mut h);
        let s = h.state_mut().refining.as_mut().unwrap();
        s.prefs.radius = 12.0;
        s.prefs.look = Look::OnBlack;
        s.prefs.output = Output::LayerMask;
        s.changed();
        if keep {
            h.get_by_label("Remember Settings").click();
            frames(&mut h);
        }
        ok(&mut h);
        let kept = h.state().tools.options.refine;
        assert_eq!(kept.radius, if keep { 12.0 } else { 0.0 });
        assert_eq!(kept.look == Look::OnBlack, keep);
    }
}
