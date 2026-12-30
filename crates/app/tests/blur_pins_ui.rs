//! Blur Gallery handles dragged on the canvas.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::dialogs::Dialog;
use photogon_core::doc::MaskStart;
use photogon_core::doc::add_mask;
use photogon_core::filter::fx::FxKind;

fn press(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

fn pin_values(h: &App) -> (f32, f32, f32) {
    match &h.state().dialog {
        Some(Dialog::Effect(d)) => {
            let v = d.fx().unwrap().values;
            (v[0], v[1], v[2])
        }
        _ => panic!("no dialog"),
    }
}

#[test]
fn blur_gallery_handles_are_dragged_on_the_canvas() {
    let mut h = with_document(200, 100);
    // Since 0.3.3 pixels get the window; a mask still has these handles.
    let tab = h.state_mut().tab_mut().unwrap();
    let id = tab.doc.active.unwrap();
    assert!(add_mask(&mut tab.doc, id, MaskStart::RevealAll));
    tab.mask_of = Some(id);
    h.step();
    let ctx = h.ctx.clone();
    h.state_mut().run_fx(&ctx, FxKind::IrisBlur);
    settle(&mut h);
    assert_eq!(pin_values(&h), (50.0, 50.0, 25.0));
    // The centre handle sits at the middle of the picture.
    let (from, to) = (
        common::screen(&h, 100.0, 50.0),
        common::screen(&h, 60.0, 30.0),
    );
    h.input_mut().events.push(egui::Event::PointerMoved(from));
    h.step();
    common::button(&mut h, from, true);
    h.step();
    for i in 1..=4 {
        let p = from + (to - from) * (i as f32 / 4.0);
        h.input_mut().events.push(egui::Event::PointerMoved(p));
        h.step();
    }
    common::button(&mut h, to, false);
    settle(&mut h);
    let (x, y, _) = pin_values(&h);
    assert!((x - 30.0).abs() < 1.5 && (y - 30.0).abs() < 1.5, "{x} {y}");
    // The radius handle sits at the right edge of the ellipse, 50 px out.
    let (from, to) = (
        common::screen(&h, 60.0 + 50.0, 30.0),
        common::screen(&h, 60.0 + 80.0, 30.0),
    );
    h.input_mut().events.push(egui::Event::PointerMoved(from));
    h.step();
    common::button(&mut h, from, true);
    h.step();
    h.input_mut().events.push(egui::Event::PointerMoved(to));
    h.step();
    common::button(&mut h, to, false);
    settle(&mut h);
    let (_, _, radius) = pin_values(&h);
    assert!((radius - 40.0).abs() < 2.0, "{radius}");
    press(&mut h, "Cancel");
}
