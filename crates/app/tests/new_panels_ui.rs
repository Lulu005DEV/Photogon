//! The panels added in 0.3: Adjustments, Brushes, Styles, Shapes, Tool
//! Presets and Notes, and the Warp Text dialog.

#![allow(clippy::unwrap_used)]

mod common;

use common::{
    App, click, drag_screen, frames, only_panel, panel_menu, run_command, screen, settle, steps,
    with_block, with_document,
};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::panels::adjustments::KINDS;
use photogon::tools::Tool;
use photogon::workspace::layout::PanelId as P;
use photogon_core::LayerKind;
use photogon_core::doc::WarpStyle;

fn layer(h: &App) -> photogon_core::Layer {
    let tab = h.state().tab().unwrap();
    tab.doc.active_layer().unwrap().clone()
}

/// Types a name into the dialog that asks for one, and accepts it.
fn name_it(h: &mut App, name: &str) {
    frames(h);
    h.get_by_role_and_label(egui::Role::TextInput, "Name")
        .type_text(name);
    frames(h);
    let ok = h.query_by_label("OK").is_some();
    click(h, if ok { "OK" } else { "Save" });
}

#[test]
fn adjustments_has_a_button_for_each_kind_and_presets() {
    let mut h = with_document(200, 150);
    only_panel(&mut h, P::Adjustments);
    for command in KINDS {
        let name = command.label().trim_end_matches('…');
        let label = format!("Add a {name} adjustment layer");
        assert!(h.get_by_label(&label).rect().width() > 20.0, "{name}");
    }
    let before = steps(&h);
    click(&mut h, "Add a Levels adjustment layer");
    settle(&mut h);
    assert!(matches!(layer(&h).props.kind, LayerKind::Adjustment(_)));
    assert!(h.state().panel_visible(P::Properties), "ready to change");
    only_panel(&mut h, P::Adjustments);
    click(&mut h, "Punchy");
    settle(&mut h);
    assert_eq!(steps(&h), before + 2, "a preset is one undo step");
    let look = layer(&h);
    assert_eq!(
        (look.props.name.as_str(), look.children().len()),
        ("Punchy", 2)
    );
    assert_ne!(common::pixel(&h, 5, 5)[3], 0);
}

#[test]
fn brushes_are_chosen_searched_saved_moved_and_deleted() {
    let mut h = with_document(200, 150);
    common::choose(&mut h, Tool::Brush);
    only_panel(&mut h, P::Brushes);
    click(&mut h, "Brush Round, soft edge");
    assert!(h.state().tools.options.brush.hardness < 0.02);
    h.state_mut().brushes.search = "marker".into();
    frames(&mut h);
    assert!(h.query_by_label("Brush Round, soft edge").is_none());
    assert!(h.query_by_label("Brush Flat marker").is_some());
    h.state_mut().brushes.search.clear();
    h.state_mut().tools.options.brush.size = 77.0;
    frames(&mut h);
    panel_menu(&mut h, P::Brushes, "New Brush…");
    h.state_mut().brushes.name.clear();
    let Some(photogon::dialogs::Dialog::Name(d)) = &mut h.state_mut().dialog else {
        panic!("no name dialog");
    };
    (d.name, d.folder) = ("Big one".into(), "Ink".into());
    click(&mut h, "OK");
    let saved = &h.state().brushes.presets[0];
    assert_eq!((saved.folder.as_str(), saved.settings.size), ("Ink", 77.0));
    h.state_mut().tools.options.brush.size = 5.0;
    click(&mut h, "Brush Big one");
    assert_eq!(h.state().tools.options.brush.size, 77.0);
    h.get_by_label("Brush Big one").click_secondary();
    frames(&mut h);
    click(&mut h, "Move to Folder");
    click(&mut h, "New Folder…");
    name_it(&mut h, "Paint");
    assert_eq!(h.state().brushes.presets[0].folder, "Paint");
    click(&mut h, "Delete Brush");
    assert!(h.state().brushes.presets.is_empty());
}

#[test]
fn a_style_goes_onto_the_selected_layers_and_yours_can_be_saved() {
    let mut h = with_block();
    only_panel(&mut h, P::Styles);
    click(&mut h, "Style Outlined");
    assert!(!layer(&h).props.effects.stroke.is_empty());
    click(&mut h, "New Style…");
    name_it(&mut h, "Mine");
    assert_eq!(h.state().settings.style_presets[0].name, "Mine");
    click(&mut h, "Clear Style");
    assert!(layer(&h).props.effects.is_empty());
    let before = steps(&h);
    click(&mut h, "Style Mine");
    assert!(!layer(&h).props.effects.stroke.is_empty());
    assert_eq!(steps(&h), before + 1);
    click(&mut h, "Delete Style");
    assert!(h.state().settings.style_presets.is_empty());
}

#[test]
fn a_shape_dragged_onto_the_picture_becomes_a_layer_there() {
    let mut h = with_document(600, 400);
    only_panel(&mut h, P::Shapes);
    let name = h.state().shapes.all().next().unwrap().name.clone();
    let from = h.get_by_label(&format!("Shape {name}")).rect().center();
    let to = screen(&h, 150.0, 120.0);
    drag_screen(&mut h, from, to);
    let made = layer(&h);
    assert!(matches!(made.props.kind, LayerKind::Shape(_)));
    let b = h.state().tab().unwrap().doc.content_bounds(made.id);
    assert!(
        (b.x + b.w / 2 - 150).abs() <= 4 && (b.y + b.h / 2 - 120).abs() <= 4,
        "{b:?}"
    );
    let before = steps(&h);
    click(&mut h, &format!("Shape {name}"));
    assert_eq!(steps(&h), before, "a click makes nothing");
    let state = h.state();
    assert_eq!(state.tools.current, Tool::CustomShape);
    assert_eq!(state.tools.options.shape.custom, name);
}

#[test]
fn tool_presets_bring_back_a_tool_and_its_settings() {
    let mut h = with_document(100, 80);
    common::choose(&mut h, Tool::Brush);
    only_panel(&mut h, P::ToolPresets);
    h.state_mut().tools.options.brush.size = 33.0;
    click(&mut h, "New Tool Preset…");
    name_it(&mut h, "Thirty three");
    h.state_mut().tools.options.brush.size = 4.0;
    common::choose(&mut h, Tool::Move);
    frames(&mut h);
    assert!(h.query_by_label("Brush: Thirty three").is_none());
    click(&mut h, "Current Tool Only");
    click(&mut h, "Brush: Thirty three");
    assert_eq!(h.state().tools.current, Tool::Brush);
    assert_eq!(h.state().tools.options.brush.size, 33.0);
    click(&mut h, "Delete Tool Preset");
    assert!(h.query_by_label("Brush: Thirty three").is_none());
}

#[test]
fn notes_are_read_written_and_deleted_one_at_a_time() {
    let mut h = with_document(200, 150);
    h.state_mut().tab_mut().unwrap().edit("Notes", |doc| {
        for (at, text) in [((10, 10), "first"), ((50, 60), "second")] {
            let id = doc.extras.marks.add_note(at);
            let note = doc.extras.marks.notes.iter_mut().find(|n| n.id == id);
            note.unwrap().text = text.into();
        }
    });
    only_panel(&mut h, P::Notes);
    let field = |h: &App| {
        use egui_kittest::kittest::NodeT;
        let label = h.query_by_label("Note 1 of 2").is_some();
        let name = if label { "Note 1 of 2" } else { "Note 2 of 2" };
        let node = h.get_by_role_and_label(egui::Role::MultilineTextInput, name);
        node.accesskit_node().value().unwrap_or_default()
    };
    assert_eq!(field(&h), "first");
    click(&mut h, "Next Note");
    assert_eq!(field(&h), "second");
    let before = steps(&h);
    h.get_by_role_and_label(egui::Role::MultilineTextInput, "Note 2 of 2")
        .click();
    frames(&mut h);
    h.get_by_role_and_label(egui::Role::MultilineTextInput, "Note 2 of 2")
        .type_text("!");
    frames(&mut h);
    click(&mut h, "Previous Note");
    settle(&mut h);
    let texts = |h: &App| -> Vec<String> {
        let marks = &h.state().tab().unwrap().doc.extras.marks;
        marks.notes.iter().map(|n| n.text.clone()).collect()
    };
    assert!(texts(&h)[1].contains('!') && texts(&h)[1].contains("second"));
    assert_eq!(steps(&h), before + 1, "typing is one undo step");
    click(&mut h, "Delete Note");
    assert_eq!(texts(&h).len(), 1);
}

#[test]
fn warp_text_shows_at_once_and_ok_is_one_undo_step() {
    let mut h = with_document(400, 200);
    common::text_layer(&mut h, (40.0, 100.0), "Bend me");
    let id = layer(&h).id;
    let warp = |h: &App| match &h.state().tab().unwrap().doc.layer(id).unwrap().props.kind {
        LayerKind::Text(spec) => spec.warp,
        _ => None,
    };
    let before = steps(&h);
    for (button, kept) in [("Cancel", false), ("OK", true)] {
        run_command(&mut h, Command::TextWarp);
        frames(&mut h);
        h.get_by_role_and_label(egui::Role::ComboBox, "Style")
            .click();
        frames(&mut h);
        click(&mut h, WarpStyle::Arc.label());
        settle(&mut h);
        assert_eq!(warp(&h).map(|w| w.style), Some(WarpStyle::Arc), "a preview");
        assert_eq!(steps(&h), before);
        click(&mut h, button);
        settle(&mut h);
        assert_eq!(warp(&h).is_some(), kept, "{button}");
    }
    assert_eq!(steps(&h), before + 1);
    run_command(&mut h, Command::Undo);
    assert!(warp(&h).is_none());
}

#[test]
fn the_type_bar_has_a_warp_button_for_a_text_layer() {
    let mut h = with_document(400, 200);
    common::text_layer(&mut h, (40.0, 100.0), "Bend me");
    frames(&mut h);
    // Properties has one too; the bar is above it.
    let all = h.get_all_by_label_contains("Bends the text of this layer");
    let top = all.min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()));
    top.unwrap().click();
    frames(&mut h);
    assert!(h.query_all_by_label("Horizontal Distortion").count() > 0);
}
