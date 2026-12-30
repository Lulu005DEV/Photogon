//! The Advanced blending section of the layer properties.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, run_command, settle, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon_core::doc::{BlendRange, Knockout};

fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

fn advanced(h: &App) -> photogon_core::doc::Advanced {
    let doc = &h.state().tab().unwrap().doc;
    doc.active_layer().unwrap().props.advanced
}

fn opened() -> App {
    let mut h = with_document(100, 100);
    click(&mut h, "New Layer");
    click(&mut h, "Advanced blending");
    h
}

#[test]
fn knockout_and_channels_change_the_layer_and_undo() {
    let mut h = opened();
    click(&mut h, "Shallow");
    assert_eq!(advanced(&h).knockout, Knockout::Shallow);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "R")
        .click();
    settle(&mut h);
    assert_eq!(advanced(&h).channels, [false, true, true]);
    assert!(h.state().tab().unwrap().modified());
    run_command(&mut h, Command::Undo);
    run_command(&mut h, Command::Undo);
    assert_eq!(advanced(&h).knockout, Knockout::None);
    assert_eq!(advanced(&h).channels, [true; 3]);
}

#[test]
fn reset_puts_blend_if_back_to_full() {
    let mut h = opened();
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Properties);
    let id = h.state().tab().unwrap().doc.active.unwrap();
    {
        let tab = h.state_mut().tab_mut().unwrap();
        tab.edit("Blend If", |doc| {
            if let Some(l) = doc.layer_mut(id) {
                l.props.advanced.blend_if.this[0] = BlendRange {
                    lo: 20,
                    lo_soft: 40,
                    hi_soft: 200,
                    hi: 220,
                };
            }
        });
    }
    settle(&mut h);
    assert!(!advanced(&h).blend_if.is_default());
    click(&mut h, "Reset Blend If");
    let after = advanced(&h).blend_if.this[0];
    assert!(advanced(&h).blend_if.is_default(), "{after:?}");
}

#[test]
fn a_pass_through_group_explains_why_the_options_are_off() {
    let mut h = with_document(100, 100);
    run_command(&mut h, Command::GroupLayers);
    // Properties has the layer's size and place first, so give it room.
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Properties);
    settle(&mut h);
    click(&mut h, "Advanced blending");
    assert!(
        h.query_by_label_contains("Set the group's blend mode to Normal")
            .is_some()
    );
}
