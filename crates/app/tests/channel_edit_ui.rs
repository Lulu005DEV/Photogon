//! Masks from channels: a copy of a color channel is worked on by itself and
//! becomes a selection, as for cutting out hair.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, click, drag, frames, only_panel, pixel, run_command, settle};
use egui::Modifiers;
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::tools::Tool;
use photogon::workspace::layout::PanelId;
use photogon_core::Document;

/// Dark hair on a light blue sky, 120 by 80, and the Channels panel.
fn hair() -> App {
    let mut h = common::harness();
    let mut doc = Document::new(120, 80, Some([120, 150, 220, 255]));
    let dark = vec![[60, 40, 30, 255]; 60 * 80];
    let area = photogon_core::IRect::new(0, 0, 60, 80);
    doc.active_layer_mut().unwrap().write_canvas8(area, &dark);
    h.state_mut().new_untitled(doc);
    only_panel(&mut h, PanelId::Channels);
    settle(&mut h);
    h
}

fn copy_of_blue(h: &mut App) {
    click(h, "Blue");
    run_command(h, C::ChannelDuplicate);
    frames(h);
    h.get_by_label("Duplicate: Blue");
    click(h, "OK");
    settle(h);
}

fn plane(h: &App, x: i32, y: i32) -> u8 {
    let whole = h.state().tab().unwrap().whole();
    whole.channels()[0].plane.get(x, y)
}

#[test]
fn a_copy_of_a_channel_is_worked_on_by_itself() {
    let mut h = hair();
    copy_of_blue(&mut h);
    let tab = h.state().tab().unwrap();
    assert!(tab.channel_edit.is_some());
    assert_eq!(tab.main_doc().channels()[0].name, "Blue copy");
    assert_eq!(pixel(&h, 100, 10), [220, 220, 220, 255], "shown in grays");
    run_command(&mut h, C::Invert);
    settle(&mut h);
    assert_eq!(pixel(&h, 100, 10), [35, 35, 35, 255]);
    choose(&mut h, Tool::Brush);
    h.state_mut().tools.options.brush.size = 14.0;
    h.state_mut().foreground = [0, 0, 0, 255];
    drag(&mut h, (90.0, 40.0), (110.0, 40.0));
    settle(&mut h);
    assert_eq!((plane(&h, 100, 40), plane(&h, 10, 40)), (0, 225));
    click(&mut h, "RGB composite");
    settle(&mut h);
    assert_eq!(
        pixel(&h, 100, 10),
        [120, 150, 220, 255],
        "the picture is back"
    );
    assert_eq!((plane(&h, 100, 40), plane(&h, 10, 40)), (0, 225));
    let steps: Vec<String> = {
        let tab = h.state().tab().unwrap();
        tab.history.labels().map(str::to_owned).collect()
    };
    assert_eq!(steps, ["Duplicate Channel", "Edit Channel"]);
    run_command(&mut h, C::Undo);
    settle(&mut h);
    assert_eq!(plane(&h, 100, 40), 220);
}

#[test]
fn ctrl_click_selects_what_is_light() {
    let mut h = hair();
    let ctrl = |h: &mut App, name: &str, more: Modifiers| {
        let at = h.get_by_label(name).rect().center();
        common::mouse::click_with(h, at, Modifiers::COMMAND | more);
        settle(h);
    };
    ctrl(&mut h, "Blue", Modifiers::NONE);
    let of = |h: &App, x: i32| {
        let doc = &h.state().tab().unwrap().doc;
        doc.selection.as_ref().map(|s| s.get(x, 10))
    };
    assert_eq!((of(&h, 100), of(&h, 10)), (Some(220), Some(30)));
    ctrl(&mut h, "Blue", Modifiers::ALT);
    // What was selected to 220 loses 220 in 255 of itself.
    assert_eq!(of(&h, 100), Some(30), "taken off again");
    run_command(&mut h, C::LoadLuminosity);
    settle(&mut h);
    let light = of(&h, 100).unwrap();
    assert!((145..155).contains(&light), "{light}");
}

#[test]
fn a_channel_becomes_a_gray_picture_of_its_own() {
    let mut h = hair();
    click(&mut h, "Green");
    run_command(&mut h, C::ChannelDuplicate);
    frames(&mut h);
    let name = h.state().tab().unwrap().name.clone();
    h.get_by_role_and_label(egui::Role::ComboBox, "Document")
        .click();
    frames(&mut h);
    click(&mut h, "New");
    click(&mut h, "OK");
    settle(&mut h);
    assert_eq!(h.state().tabs.len(), 2, "{name}");
    let tab = h.state().tab().unwrap();
    assert_eq!(
        (tab.name.as_str(), tab.doc.info.mode.short()),
        ("Green copy", "Gray")
    );
    assert_eq!(pixel(&h, 100, 10), [150, 150, 150, 255]);
}

#[test]
fn other_commands_go_back_to_the_picture_first() {
    let mut h = hair();
    copy_of_blue(&mut h);
    run_command(&mut h, C::NewLayer);
    let tab = h.state().tab().unwrap();
    assert!(tab.channel_edit.is_none());
    assert_eq!(tab.doc.layer_count(), 2);
}
