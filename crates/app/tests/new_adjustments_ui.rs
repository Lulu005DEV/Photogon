//! 0.3 Phase 16: Light, Color and Vibrance, Clarity and Dehaze, and Grain as
//! adjustment layers.

#![allow(clippy::unwrap_used)]

mod common;

use common::panels::only_panel;
use common::{App, drag, pixel, run_command, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::workspace::layout::PanelId;
use photogon_core::adjust::{Adjustment, ColorVibrance};
use photogon_core::{Layer, LayerKind};

fn settings(h: &App) -> Adjustment {
    let tab = h.state().tab().unwrap();
    match &tab.doc.active_layer().unwrap().props.kind {
        LayerKind::Adjustment(a) => (**a).clone(),
        other => panic!("not an adjustment: {other:?}"),
    }
}

fn change(h: &mut App, to: Adjustment) {
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    tab.edit("Change", |doc| {
        doc.layer_mut(id).unwrap().props.kind = LayerKind::Adjustment(Box::new(to));
    });
    settle(h);
}

/// A 100 x 100 page of one colour.
fn page(rgb: [u8; 3]) -> App {
    let mut h = with_document(100, 100);
    let tab = h.state_mut().tab_mut().unwrap();
    tab.edit("Fill", |doc| {
        let mut layer = Layer::raster(doc.allocate_id(), "Page");
        for (x, y) in (0..100).flat_map(|x| (0..100).map(move |y| (x, y))) {
            layer.pixels.set8(x, y, [rgb[0], rgb[1], rgb[2], 255]);
        }
        let id = doc.insert_top(layer);
        doc.active = Some(id);
    });
    settle(&mut h);
    h
}

#[test]
fn light_can_go_back_to_the_older_sliders_and_forth() {
    let mut h = page([100, 100, 100]);
    only_panel(&mut h, PanelId::Properties);
    run_command(&mut h, C::Light);
    let Adjustment::Light(mut light) = settings(&h) else {
        panic!("not Light");
    };
    assert_eq!(pixel(&h, 50, 50), [100, 100, 100, 255]);
    light.exposure = 1.0;
    light.contrast = 20;
    change(&mut h, Adjustment::Light(light));
    assert!(pixel(&h, 50, 50)[0] > 130, "{:?}", pixel(&h, 50, 50));
    h.get_by_label("Legacy").click();
    settle(&mut h);
    let old = settings(&h);
    assert!(matches!(
        old,
        Adjustment::BrightnessContrast { contrast: 20, .. }
    ));
    h.get_by_label("Current").click();
    settle(&mut h);
    assert!(matches!(settings(&h), Adjustment::Light(l) if l.contrast == 20));
}

#[test]
fn the_white_balance_eyedropper_makes_a_cast_gray() {
    let mut h = page([150, 128, 100]);
    only_panel(&mut h, PanelId::Properties);
    run_command(&mut h, C::ColorAndVibrance);
    h.get_by_label_contains("White balance: click").click();
    settle(&mut h);
    drag(&mut h, (50.0, 50.0), (50.0, 50.0));
    let Adjustment::ColorVibrance(v) = settings(&h) else {
        panic!("not Color and Vibrance");
    };
    assert!(v.temperature < 0, "the cast was warm: {v:?}");
    let [r, g, b, _] = pixel(&h, 50, 50);
    assert!(r.abs_diff(g) <= 2 && g.abs_diff(b) <= 2, "{r} {g} {b}");
    assert_ne!(v, ColorVibrance::default());
}

#[test]
fn grain_and_clarity_are_layers_with_masks() {
    let mut h = page([128, 128, 128]);
    run_command(&mut h, C::GrainLayer);
    let row: Vec<_> = (10..40).map(|x| pixel(&h, x, 50)[0]).collect();
    assert!(row.iter().any(|v| *v != row[0]), "specks: {row:?}");
    let layer = h.state().tab().unwrap().doc.active_layer().unwrap();
    assert!(layer.mask.is_some());
    run_command(&mut h, C::Undo);
    run_command(&mut h, C::ClarityDehaze);
    assert_eq!(pixel(&h, 50, 50), [128, 128, 128, 255], "nothing set yet");
}
