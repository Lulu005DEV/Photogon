//! Create Layers, Scale Effects, purging, the clean-up scripts, Pattern
//! Preview and the color table.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::PathBuf;

use common::{App, click, frames, pixel, run_command, settle, with_block};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::files::{FilePicker, Filter};
use photogon_core::doc::DropShadow;

fn styled() -> App {
    let mut h = with_block();
    let doc = &mut h.state_mut().tab_mut().unwrap().doc;
    let id = doc.active.unwrap();
    doc.layer_mut(id).unwrap().props.effects.drop_shadow = vec![DropShadow {
        size: 8.0,
        ..DropShadow::default()
    }];
    settle(&mut h);
    h
}

fn count(h: &App) -> usize {
    h.state().tab().unwrap().doc.layer_count()
}

#[test]
fn a_style_becomes_a_layer_and_can_be_scaled_and_hidden() {
    let mut h = styled();
    let size = |h: &App| {
        let doc = &h.state().tab().unwrap().doc;
        doc.active_layer().unwrap().props.effects.clone()
    };
    run_command(&mut h, C::StyleScale);
    frames(&mut h);
    let field = h.get_by_label("Scale");
    field.click();
    settle(&mut h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    settle(&mut h);
    h.get_by_label("Scale").type_text("200");
    click(&mut h, "OK");
    assert_eq!(size(&h).drop_shadow[0].size, 16.0);
    run_command(&mut h, C::StyleHideAll);
    assert!(size(&h).hidden);
    run_command(&mut h, C::StyleHideAll);
    assert!(!size(&h).hidden);
    let before = count(&h);
    run_command(&mut h, C::StyleToLayers);
    settle(&mut h);
    assert_eq!(count(&h), before + 1);
    assert!(size(&h).is_empty());
}

#[test]
fn purging_lets_the_steps_go_and_the_picture_stays() {
    let mut h = with_block();
    run_command(&mut h, C::Invert);
    settle(&mut h);
    let now = pixel(&h, 5, 5);
    let changed = h.state().tab().unwrap().modified();
    run_command(&mut h, C::PurgeHistories);
    click(&mut h, "OK");
    let tab = h.state().tab().unwrap();
    assert!(!tab.history.can_undo());
    assert_eq!((pixel(&h, 5, 5), tab.modified()), (now, changed));
}

#[test]
fn hidden_layers_go_at_once() {
    let mut h = with_block();
    run_command(&mut h, C::NewLayer);
    run_command(&mut h, C::HideLayers);
    let before = count(&h);
    run_command(&mut h, C::DeleteHidden);
    settle(&mut h);
    assert_eq!(count(&h), before - 1);
}

#[test]
fn pattern_preview_repeats_the_picture() {
    let mut h = with_block();
    let look = |h: &App| h.state().tab().unwrap().view.look().seen.w;
    let before = look(&h);
    run_command(&mut h, C::PatternPreview);
    frames(&mut h);
    assert!(look(&h) > before, "tiles all round are wanted");
    run_command(&mut h, C::PatternPreview);
    assert_eq!(look(&h), before);
}

struct To(PathBuf);

impl FilePicker for To {
    fn open(&mut self, _: Option<&eframe::Frame>) -> Option<PathBuf> {
        None
    }

    fn save(&mut self, _: Option<&eframe::Frame>, _: &str, _: &[Filter]) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

#[test]
fn the_adjustments_are_written_as_a_table() {
    let mut h = with_block();
    assert!(!C::ExportLookup.enabled(h.state()));
    h.state_mut().new_adjustment_layer(C::HueSaturation);
    settle(&mut h);
    let path = common::temp_path("look.cube");
    h.state_mut().picker = Box::new(To(path.clone()));
    run_command(&mut h, C::ExportLookup);
    settle(&mut h);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("LUT_3D_SIZE 33"), "{}", &text[..60]);
    assert_eq!(text.lines().count(), 2 + 33 * 33 * 33);
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn scale_and_rotate_are_in_the_transform_menu() {
    use photogon::transforming::Only;
    let mut h = with_block();
    for (command, only) in [
        (C::TransformScale, Only::Scale),
        (C::TransformRotate, Only::Rotate),
    ] {
        run_command(&mut h, command);
        assert_eq!(h.state().transform.as_ref().map(|t| t.only), Some(only));
        h.key_press(egui::Key::Escape);
        settle(&mut h);
        assert!(h.state().transform.is_none());
    }
}

#[test]
fn escape_turns_the_view_back() {
    let mut h = with_block();
    common::choose(&mut h, photogon::tools::Tool::RotateView);
    h.state_mut().tab_mut().unwrap().view.rotate_to(0.5);
    frames(&mut h);
    h.key_press(egui::Key::Escape);
    frames(&mut h);
    assert_eq!(h.state().tab().unwrap().view.angle, 0.0);
}

#[test]
fn a_saved_path_can_be_the_clipping_path() {
    let mut h = common::with_document(120, 90);
    common::triangle(&mut h, (20.0, 20.0), (80.0, 20.0), (50.0, 70.0));
    {
        let path = &mut h.state_mut().tab_mut().unwrap().doc.paths[0];
        (path.work, path.name) = (false, "Shoe".into());
    }
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Paths);
    common::panel_menu(
        &mut h,
        photogon::workspace::layout::PanelId::Paths,
        "Clipping Path…",
    );
    click(&mut h, "OK");
    assert_eq!(common::paths(&h)[0].clipping, Some(0.0));
    common::panel_menu(
        &mut h,
        photogon::workspace::layout::PanelId::Paths,
        "Clipping Path…",
    );
    h.get_by_role_and_label(egui::Role::ComboBox, "Path")
        .click();
    frames(&mut h);
    click(&mut h, "None");
    click(&mut h, "OK");
    assert_eq!(common::paths(&h)[0].clipping, None);
}
