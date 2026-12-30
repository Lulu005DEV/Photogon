//! The buttons of Layers, Channels and Paths stay in sight at the foot of
//! the panel, however low its group is.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, frames, with_document};
use egui::Rect;
use egui_kittest::kittest::Queryable;

fn rect(h: &App, label: &str) -> Rect {
    h.get_by_label(label).rect()
}

#[test]
fn the_buttons_stay_at_the_foot_of_a_low_group() {
    for (open, button) in [
        ("Layers panel", "Delete Layer"),
        ("Channels panel", "Delete Channel"),
        ("Paths panel", "Delete path"),
    ] {
        let mut h = with_document(100, 100);
        h.get_by_label(open).click();
        frames(&mut h);
        for height in [60.0, 150.0, 900.0] {
            h.state_mut().settings.layout.right[0].groups[2].height = height;
            h.run_steps(4);
            let menu = open.replace("panel", "menu");
            let (bar, low) = (rect(&h, &menu), rect(&h, button));
            // The status bar is below the dock.
            let end = h.ctx.content_rect().bottom() - 20.0;
            assert!(
                low.top() > bar.bottom(),
                "{open} at {height}: below the tabs"
            );
            assert!(low.bottom() <= end, "{open} at {height}: in sight");
        }
    }
}

#[test]
fn a_low_layers_panel_adds_a_layer_with_its_button() {
    let mut h = with_document(100, 100);
    h.state_mut().settings.layout.right[0].groups[2].height = 60.0;
    h.run_steps(4);
    let before = h.state().tab().unwrap().doc.layers().count();
    h.get_by_label("New Layer").click();
    frames(&mut h);
    assert_eq!(h.state().tab().unwrap().doc.layers().count(), before + 1);
}
