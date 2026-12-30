//! The preview inside filter dialogs, the filters that run at once, and
//! Convert for Smart Filters.

#![allow(clippy::unwrap_used)]

mod common;

use common::panels::click;
use common::{App, pixel, run_command, screen, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::dialogs::Dialog;
use photogon_core::filter::fx::FxKind;
use photogon_core::{IRect, LayerKind, Px};

/// Black and white squares of 20 pixels.
fn squares() -> App {
    let mut h = with_document(800, 600);
    let tab = h.state_mut().tab_mut().unwrap();
    tab.edit("Squares", |doc| {
        let px: Vec<Px> = (0..800 * 600)
            .map(|i| {
                let on = (i % 800 / 20 + i / 800 / 20) % 2 == 0;
                let v = f32::from(u8::from(on));
                [v, v, v, 1.0]
            })
            .collect();
        let canvas = IRect::new(0, 0, 800, 600);
        doc.active_layer_mut().unwrap().write_canvas(canvas, &px);
    });
    settle(&mut h);
    h
}

fn center(h: &App) -> (f32, f32) {
    match &h.state().dialog {
        Some(Dialog::Effect(d)) => d.pane.center.unwrap(),
        _ => panic!("no filter dialog"),
    }
}

#[test]
fn a_click_on_the_canvas_aims_the_pane_and_the_buttons_zoom() {
    let mut h = squares();
    run_command(&mut h, C::GaussianBlur);
    settle(&mut h);
    h.get_by_label("Preview of the filter");
    assert_eq!(center(&h), (400.0, 300.0));
    let at = screen(&h, 600.0, 400.0);
    common::mouse::click_at(&mut h, at, egui::PointerButton::Primary);
    settle(&mut h);
    let (x, y) = center(&h);
    assert!(
        (x - 600.0).abs() < 2.0 && (y - 400.0).abs() < 2.0,
        "{x} {y}"
    );
    h.get_by_label("100%");
    click(&mut h, "Preview larger");
    h.get_by_label("200%");
    let pane = h.get_by_label("Preview of the filter").rect().center();
    common::drag_screen(&mut h, pane, pane + egui::vec2(-40.0, 0.0));
    assert!((center(&h).0 - x - 20.0).abs() < 3.0, "{:?}", center(&h));
}

#[test]
fn without_preview_the_canvas_stays_and_the_pane_goes_on() {
    let mut h = squares();
    run_command(&mut h, C::GaussianBlur);
    settle(&mut h);
    assert_ne!(pixel(&h, 20, 5), [0, 0, 0, 255]);
    click(&mut h, "Preview");
    settle(&mut h);
    assert_eq!(pixel(&h, 20, 5), [0, 0, 0, 255]);
    let preview = h.state().preview.as_ref().unwrap();
    assert!(preview.result.is_some() && preview.count > 0);
    click(&mut h, "OK");
    settle(&mut h);
    assert_ne!(pixel(&h, 20, 5), [0, 0, 0, 255]);
}

#[test]
fn filters_without_settings_apply_at_once() {
    for kind in [FxKind::Average, FxKind::Blur, FxKind::BlurMore] {
        let mut h = squares();
        let steps = common::steps(&h);
        let ctx = h.ctx.clone();
        h.state_mut().run_fx(&ctx, kind);
        settle(&mut h);
        assert!(h.state().dialog.is_none());
        assert_eq!(common::steps(&h), steps + 1);
        assert_ne!(pixel(&h, 20, 5), [0, 0, 0, 255], "{}", kind.label());
    }
}

#[test]
fn convert_for_smart_filters_makes_a_smart_object() {
    let mut h = squares();
    click(&mut h, "Filter");
    click(&mut h, "Convert for Smart Filters");
    settle(&mut h);
    let doc = &h.state().tab().unwrap().doc;
    let kind = &doc.active_layer().unwrap().props.kind;
    assert!(matches!(kind, LayerKind::Smart(_)));
}
