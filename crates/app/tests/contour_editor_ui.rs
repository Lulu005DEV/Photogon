//! 0.3 Phase 19.5 and 19.6: the contour editor of the Layer Style window, and
//! the noise settings of the gradient editor.

#![allow(clippy::unwrap_used)]

mod common;

use common::picker::FixedPicker;
use common::{App, choose, click, drag, run_command, settle, temp_path, with_document};
use egui::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::tools::Tool;
use photogon_core::doc::Contour;

/// A square on its own layer with the Layer Style window at its shadow.
fn shadow() -> App {
    let mut h = with_document(200, 200);
    run_command(&mut h, Command::NewLayer);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (40.0, 40.0), (160.0, 160.0));
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::Deselect);
    run_command(&mut h, Command::StyleDropShadow);
    settle(&mut h);
    h
}

fn contour(h: &mut App) -> Contour {
    let Some(Dialog::Style(d)) = &mut h.state_mut().dialog else {
        panic!("the window closed");
    };
    d.effects_mut().drop_shadow[0].contour.clone()
}

#[test]
fn a_contour_gets_points_that_are_smooth_or_corners_and_is_kept() {
    let mut h = shadow();
    click(&mut h, "Edit Contour");
    settle(&mut h);
    let area = h.get_by_label("Contour curve").rect();
    let at = area.min + egui::vec2(area.width() * 0.5, area.height() * 0.1);
    h.hover_at(at);
    common::button(&mut h, at, true);
    h.step();
    common::button(&mut h, at, false);
    settle(&mut h);
    let c = contour(&mut h);
    assert_eq!(c.points.len(), 3);
    assert!((c.points[1].0 - 0.5).abs() < 0.02, "{c:?}");
    assert!((c.points[1].1 - 0.9).abs() < 0.02, "{c:?}");
    assert!(!c.is_smooth(1));
    h.get_by_role_and_label(Role::CheckBox, "Corner").click();
    settle(&mut h);
    assert!(contour(&mut h).is_smooth(1));

    // Kept under a name, chosen again after another.
    h.get_by_role(Role::TextInput).click();
    common::frames(&mut h);
    h.input_mut().events.push(egui::Event::Text("Hill".into()));
    settle(&mut h);
    click(&mut h, "New");
    assert_eq!(h.state().settings.contours[0].0, "Hill");
    click(&mut h, "Contour Cone");
    assert_eq!(contour(&mut h), Contour::preset(1));
    click(&mut h, "Contour Hill");
    assert_eq!(contour(&mut h).points.len(), 3);

    // Out to a file and in again.
    let path = temp_path("mine.shc");
    h.state_mut().picker = Box::new(FixedPicker(path.clone()));
    click(&mut h, "Save Contours…");
    settle(&mut h);
    assert!(std::fs::read(&path).unwrap().starts_with(b"8BFS"));
    h.state_mut().settings.contours.clear();
    settle(&mut h);
    if h.query_by_label("Load Contours…").is_none() {
        click(&mut h, "Edit Contour");
    }
    click(&mut h, "Load Contours…");
    settle(&mut h);
    let kept = &h.state().settings.contours;
    assert_eq!(kept.len(), 1);
    assert!(kept[0].1.is_smooth(1));
}

#[test]
fn a_gradient_can_be_made_of_noise_and_becomes_solid_again() {
    let mut h: App = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1360.0, 2200.0))
        .with_step_dt(1.0 / 60.0)
        .build_eframe(|cc| photogon::PhotogonApp::with_config(&cc.egui_ctx, None));
    let doc = photogon_core::Document::new(100, 100, Some([255; 4]));
    h.state_mut().new_untitled(doc);
    settle(&mut h);
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Gradients);
    settle(&mut h);
    click(&mut h, "Gradient bar");
    let solid = h.state().tools.options.gradient_ramp.clone().unwrap();
    let choose_kind = |h: &mut App, name: &str| {
        h.get_by_role_and_label(Role::ComboBox, "Gradient Type")
            .click();
        settle(h);
        h.get_all_by_label(name).last().unwrap().click();
        settle(h);
    };
    choose_kind(&mut h, "Noise");
    let ramp = |h: &App| h.state().tools.options.gradient_ramp.clone().unwrap();
    let first = ramp(&h).noise.unwrap();
    click(&mut h, "Randomize");
    assert_ne!(ramp(&h).noise.unwrap().seed, first.seed);
    assert!(h.query_by_label("Opacity from").is_none());
    click(&mut h, "Add Transparency");
    assert!(ramp(&h).noise.unwrap().transparency);
    assert!(
        !h.get_by_label("Opacity from")
            .accesskit_node()
            .is_disabled()
    );
    choose_kind(&mut h, "Solid");
    assert_eq!(ramp(&h), solid);
}
