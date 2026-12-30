//! 0.3 Phase 5: arranging and picking layers from the keyboard, blend-mode
//! keys, the Layer menu's new commands and the numbers in Properties.

#![allow(clippy::unwrap_used)]

mod common;

use common::{
    App, choose, click, only_panel, pixel, run_command, settle, type_into, with_document,
};
use egui::{Key, Modifiers, Role};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon::tools::Tool;
use photogon::workspace::layout::PanelId;
use photogon_core::blend::BlendMode;
use photogon_core::{IRect, Layer, LayerId};

const RED: [u8; 4] = [200, 0, 0, 255];
const ALT: Modifiers = Modifiers::ALT;
const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const ALT_SHIFT: Modifiers = Modifiers::ALT.plus(Modifiers::SHIFT);

/// Background, "A", "B" and "C", bottom first; each has a red block.
fn picture() -> (App, [LayerId; 4]) {
    let mut h = with_document(640, 420);
    let doc = &mut h.state_mut().tab_mut().unwrap().doc;
    doc.make_bottom_background();
    let paper = doc.active.unwrap();
    let ids = [("A", 20), ("B", 220), ("C", 420)].map(|(name, x)| {
        let mut layer = Layer::raster(doc.allocate_id(), name);
        let area = IRect::new(x, 100, 100, 200);
        layer.write_canvas8(area, &vec![RED; area.area()]);
        doc.insert_top(layer)
    });
    settle(&mut h);
    (h, [paper, ids[0], ids[1], ids[2]])
}

fn press(h: &mut App, keys: Modifiers, key: Key) {
    h.key_press_modifiers(keys, key);
    settle(h);
}

fn root(h: &App) -> Vec<LayerId> {
    h.state().tab().unwrap().doc.root().to_vec()
}

fn active(h: &App) -> LayerId {
    h.state().tab().unwrap().doc.active.unwrap()
}

#[test]
fn front_and_back_from_the_keyboard_whatever_the_keyboard_calls_the_key() {
    let (mut h, [paper, a, b, c]) = picture();
    press(&mut h, CTRL_SHIFT, Key::OpenBracket);
    assert_eq!(root(&h), [paper, c, a, b], "not below the Background");
    // US and UK keyboards report "}" for Shift+].
    press(&mut h, CTRL_SHIFT, Key::CloseCurlyBracket);
    assert_eq!(root(&h), [paper, a, b, c]);
    run_command(&mut h, Command::SelectAllLayers);
    let picked = h.state().tab().unwrap().targets();
    assert_eq!(picked, [a, b, c], "all but the Background");
    run_command(&mut h, Command::ReverseLayers);
    assert_eq!(root(&h), [paper, c, b, a]);
}

#[test]
fn alt_brackets_walk_and_extend_past_hidden_layers() {
    let (mut h, [paper, a, b, c]) = picture();
    press(&mut h, ALT, Key::OpenBracket);
    assert_eq!(active(&h), b);
    let doc = &mut h.state_mut().tab_mut().unwrap().doc;
    doc.layer_mut(a).unwrap().props.visible = false;
    press(&mut h, ALT, Key::OpenBracket);
    assert_eq!(active(&h), paper, "a hidden layer is passed over");
    press(&mut h, ALT, Key::Period);
    assert_eq!(active(&h), c);
    press(&mut h, ALT_SHIFT, Key::OpenCurlyBracket);
    assert_eq!(h.state().tab().unwrap().targets(), [b, c]);
    press(&mut h, ALT, Key::Comma);
    assert_eq!(active(&h), paper);
}

#[test]
fn shift_plus_and_minus_step_the_layer_or_the_tool() {
    let (mut h, _) = picture();
    choose(&mut h, Tool::Move);
    let blend = |h: &App| {
        let doc = &h.state().tab().unwrap().doc;
        doc.active_layer().unwrap().props.blend
    };
    // The key reports itself as "+" while Shift is down.
    press(&mut h, Modifiers::SHIFT, Key::Plus);
    assert_eq!(blend(&h), BlendMode::ALL[1]);
    press(&mut h, Modifiers::SHIFT, Key::Minus);
    assert_eq!(blend(&h), BlendMode::Normal);
    choose(&mut h, Tool::Brush);
    press(&mut h, Modifiers::SHIFT, Key::Plus);
    assert_eq!(blend(&h), BlendMode::Normal, "the layer is left alone");
    assert_eq!(h.state().tools.options.brush.blend, BlendMode::ALL[1]);
}

#[test]
fn layer_via_copy_and_cut_drop_the_selection() {
    let (mut h, _) = picture();
    choose(&mut h, Tool::RectSelect);
    for (key, command) in [
        (Modifiers::COMMAND, Command::LayerViaCopy),
        (CTRL_SHIFT, Command::LayerViaCut),
    ] {
        let id = root(&h)[3];
        h.state_mut().tab_mut().unwrap().doc.active = Some(id);
        common::drag(&mut h, (430.0, 110.0), (470.0, 150.0));
        press(&mut h, key, Key::J);
        let doc = &h.state().tab().unwrap().doc;
        assert!(doc.selection.is_none(), "{command:?}");
        let made = doc.active_layer().unwrap();
        assert_eq!(made.pixel_bounds(), IRect::new(430, 110, 40, 40));
    }
    run_command(&mut h, Command::Reselect);
    assert!(h.state().tab().unwrap().doc.selection.is_some());
}

#[test]
fn hide_rename_and_duplicate_from_the_menu() {
    let (mut h, [.., c]) = picture();
    press(&mut h, Modifiers::COMMAND, Key::Comma);
    assert!(!h.state().tab().unwrap().doc.is_shown(c));
    press(&mut h, Modifiers::COMMAND, Key::Comma);
    assert!(h.state().tab().unwrap().doc.is_shown(c));
    run_command(&mut h, Command::RenameLayer);
    assert_eq!(
        h.state().layer_panel.renaming.as_ref().map(|r| r.0),
        Some(c)
    );
    h.key_press(Key::Escape);
    settle(&mut h);
    run_command(&mut h, Command::DuplicateLayer);
    type_into(&mut h, "As", "Sky");
    click(&mut h, "OK");
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.active_layer().unwrap().props.name, "Sky");
    run_command(&mut h, Command::DuplicateLayer);
    click(&mut h, "Document");
    click(&mut h, "New");
    click(&mut h, "OK");
    settle(&mut h);
    assert_eq!(h.state().tabs.len(), 2);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!((doc.width, doc.layer_count()), (640, 1));
}

#[test]
fn group_dialogs_and_matting() {
    let (mut h, [_, a, b, c]) = picture();
    let tab = h.state_mut().tab_mut().unwrap();
    tab.chosen = vec![b, c];
    run_command(&mut h, Command::GroupFromLayers);
    type_into(&mut h, "Name", "Pair");
    click(&mut h, "OK");
    let doc = &h.state().tab().unwrap().doc;
    let group = doc.active_layer().unwrap();
    assert_eq!(
        (group.props.name.as_str(), group.children()),
        ("Pair", &[b, c][..])
    );
    let tab = h.state_mut().tab_mut().unwrap();
    tab.doc.active = Some(a);
    let layer = tab.doc.layer_mut(a).unwrap();
    // A one-pixel green fringe down the left side.
    layer.write_canvas8(IRect::new(20, 100, 1, 200), &vec![[0, 255, 0, 255]; 200]);
    settle(&mut h);
    assert_eq!(pixel(&h, 20, 200), [0, 255, 0, 255]);
    run_command(&mut h, Command::Defringe);
    assert!(matches!(h.state().dialog, Some(Dialog::Defringe { .. })));
    click(&mut h, "OK");
    settle(&mut h);
    assert_eq!(pixel(&h, 20, 200), RED);
}

#[test]
fn vector_masks_come_from_paths_and_follow_the_path_tools() {
    let (mut h, [.., c]) = picture();
    common::triangle(&mut h, (420.0, 100.0), (520.0, 100.0), (420.0, 300.0));
    run_command(&mut h, Command::VectorMaskPath);
    assert_eq!(pixel(&h, 430, 120), RED);
    assert_eq!(pixel(&h, 510, 290), [255; 4], "outside the path");
    assert!(!Command::VectorMaskReveal.enabled(h.state()));
    // Direct Selection moves a corner of the mask itself.
    choose(&mut h, Tool::DirectSelect);
    common::drag(&mut h, (420.0, 300.0), (520.0, 300.0));
    assert_eq!(pixel(&h, 512, 270), RED);
    assert_eq!(pixel(&h, 430, 290), [255; 4]);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.paths[0].subpaths[0].anchors[2].point, [420.0, 300.0]);
    run_command(&mut h, Command::Undo);
    assert_eq!(pixel(&h, 430, 270), RED);
    run_command(&mut h, Command::VectorMaskToggle);
    assert_eq!(pixel(&h, 510, 290), RED);
    run_command(&mut h, Command::VectorMaskToggle);
    run_command(&mut h, Command::VectorMaskRasterize);
    let layer = h.state().tab().unwrap().doc.layer(c).unwrap();
    assert!(layer.mask.is_some() && layer.props.vector_mask.is_none());
    assert_eq!(pixel(&h, 510, 290), [255; 4]);
}

#[test]
fn properties_moves_sizes_and_turns_by_number_and_lines_layers_up() {
    let (mut h, [_, a, _, c]) = picture();
    only_panel(&mut h, PanelId::Properties);
    let bounds = |h: &App, id| {
        let doc = &h.state().tab().unwrap().doc;
        doc.layer(id).unwrap().pixel_bounds()
    };
    let set = |h: &mut App, field: &str, text: &str| {
        type_into(h, field, text);
        press(h, Modifiers::NONE, Key::Enter);
    };
    set(&mut h, "X", "300");
    assert_eq!(bounds(&h, c), IRect::new(300, 100, 100, 200));
    set(&mut h, "W", "50");
    assert_eq!(bounds(&h, c), IRect::new(300, 100, 50, 100), "linked");
    set(&mut h, "Angle", "90");
    assert_eq!(bounds(&h, c), IRect::new(275, 125, 100, 50));
    run_command(&mut h, Command::Undo);
    assert_eq!(bounds(&h, c), IRect::new(300, 100, 50, 100));
    let tab = h.state_mut().tab_mut().unwrap();
    tab.chosen = vec![a, c];
    settle(&mut h);
    // The Move tool's bar has the same button; Properties comes last.
    let same = h.get_all_by_role_and_label(Role::Button, "Align Bottom Edges");
    same.last().unwrap().click();
    settle(&mut h);
    assert_eq!(bounds(&h, c).bottom(), bounds(&h, a).bottom());
}
