//! The Layer Style window: defaults, bevel pages, Preview and New Style.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, drag, pixel, run_command, settle, with_document};
use egui::Role;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::tools::Tool;

const WHITE: [u8; 4] = [255; 4];

/// A white page with a black square (40..160) on its own layer.
/// A white page with a black square (40..160) on its own layer.
fn square() -> App {
    let mut h = with_document(200, 200);
    run_command(&mut h, Command::NewLayer);
    choose(&mut h, Tool::RectSelect);
    drag(&mut h, (40.0, 40.0), (160.0, 160.0));
    run_command(&mut h, Command::FillForeground);
    run_command(&mut h, Command::Deselect);
    h
}

fn effects(h: &App) -> photogon_core::doc::LayerEffects {
    let doc = &h.state().tab().unwrap().doc;
    doc.active_layer().unwrap().props.effects.clone()
}

fn open_window(h: &mut App) {
    run_command(h, Command::LayerStyle);
    assert!(matches!(h.state().dialog, Some(Dialog::Style(_))));
}

fn tick(h: &mut App, label: &str) {
    h.get_by_role_and_label(Role::CheckBox, label).click();
    settle(h);
}

fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

#[test]
fn make_default_gives_new_effects_the_same_settings() {
    let mut h = square();
    run_command(&mut h, Command::StyleDropShadow);
    if let Some(Dialog::Style(d)) = &mut h.state_mut().dialog {
        d.effects_mut().drop_shadow[0].distance = 33.0;
    }
    settle(&mut h);
    click(&mut h, "Make Default");
    click(&mut h, "Add another Drop Shadow");
    if let Some(Dialog::Style(d)) = &mut h.state_mut().dialog {
        assert_eq!(d.effects_mut().drop_shadow[1].distance, 33.0);
        d.effects_mut().drop_shadow[1].distance = 5.0;
    }
    settle(&mut h);
    click(&mut h, "Reset to Default");
    click(&mut h, "OK");
    let list = effects(&h).drop_shadow;
    assert_eq!((list.len(), list[1].distance), (2, 33.0));
}

#[test]
fn contour_and_texture_have_pages_under_bevel() {
    let mut h = square();
    open_window(&mut h);
    click_page(&mut h, "Texture");
    click_page(&mut h, "Contour");
    click(&mut h, "OK");
    let bevel = effects(&h).bevel.expect("the page brings a bevel with it");
    assert!(bevel.contour_on && bevel.texture.is_some_and(|t| t.enabled));
}

/// The name beside a tick box, not the box.
fn click_page(h: &mut App, name: &str) {
    h.get_by_role_and_label(Role::Button, name).click();
    settle(h);
}

#[test]
fn the_preview_tick_shows_the_picture_without_the_style() {
    let mut h = square();
    open_window(&mut h);
    tick(&mut h, "Drop Shadow");
    assert_ne!(pixel(&h, 100, 163), WHITE);
    click(&mut h, "Preview");
    assert_eq!(pixel(&h, 100, 163), WHITE);
    h.get_by_label("Sample of the style");
    click(&mut h, "OK");
    assert_ne!(pixel(&h, 100, 163), WHITE);
}

#[test]
fn a_style_can_be_kept_from_the_window() {
    let mut h = square();
    run_command(&mut h, Command::StyleStroke);
    click(&mut h, "New Style…");
    h.get_by_label("Name").focus();
    h.run_steps(2);
    h.get_by_label("Name").type_text("Mine");
    h.run_steps(2);
    click(&mut h, "Add to My Styles");
    let kept = &h.state().settings.style_presets;
    assert_eq!((kept.len(), kept[0].name.as_str()), (1, "Mine"));
}
