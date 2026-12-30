//! The Gradients panel and the Gradient Map dialog.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, run_command, settle, with_document};
use egui_kittest::kittest::{NodeT, Queryable};
use photogon::commands::Command;

#[test]
fn the_gradients_panel_edits_saves_and_deletes_gradients() {
    let mut h: App = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1360.0, 2200.0))
        .with_step_dt(1.0 / 60.0)
        .build_eframe(|cc| photogon::PhotogonApp::with_config(&cc.egui_ctx, None));
    let doc = photogon_core::Document::new(100, 100, Some([255; 4]));
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Gradients);
    for _ in 0..25 {
        h.step();
    }
    h.get_by_label("Gradient bar").click();
    h.step();
    let ramp = h.state().tools.options.gradient_ramp.clone().unwrap();
    assert_eq!(ramp.stops.len(), 3, "clicking the bar adds a stop");
    h.get_by_label("Delete stop").click();
    h.step();
    h.step();
    assert_eq!(
        h.state()
            .tools
            .options
            .gradient_ramp
            .as_ref()
            .unwrap()
            .stops
            .len(),
        2
    );
    assert!(
        h.get_by_label("Delete stop").accesskit_node().is_disabled(),
        "two stops must stay"
    );
    h.state_mut().gradients.name = "Mine".into();
    h.step();
    h.get_by_label("Save gradient").click();
    h.step();
    assert!(h.state().gradients.is_saved("Mine"));
    h.get_by_label("Delete gradient").click();
    h.step();
    assert!(!h.state().gradients.is_saved("Mine"));
}

#[test]
fn the_gradient_map_dialog_has_the_editor_and_keeps_several_colours() {
    use photogon::dialogs::{Dialog, Effect};
    use photogon_core::adjust::Adjustment;
    let mut h = with_document(100, 100);
    h.state_mut().foreground = [0, 0, 0, 255];
    h.state_mut().background = [255, 255, 255, 255];
    run_command(&mut h, Command::GradientMap);
    h.get_by_label("Gradient bar").click();
    h.step();
    h.step();
    {
        let Some(Dialog::Effect(d)) = &h.state().dialog else {
            panic!("the Gradient Map dialog should be open");
        };
        let Effect::Adjust(Adjustment::GradientMap { ramp, dark, light }) = &d.effect else {
            panic!("not a gradient map");
        };
        assert_eq!(ramp.as_ref().unwrap().stops.len(), 3, "a stop was added");
        assert_eq!((*dark, *light), ([0, 0, 0, 255], [255, 255, 255, 255]));
    }
    h.get_by_label("OK").click();
    settle(&mut h);
    let layer = h
        .state()
        .tab()
        .unwrap()
        .doc
        .active_layer()
        .unwrap()
        .pixels
        .get8(5, 5);
    assert!(layer[0] > 240, "white maps to the last color: {layer:?}");
}
