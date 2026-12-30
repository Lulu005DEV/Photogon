//! The Type menu, Find and Replace, Check Spelling, Glyphs, Warp Text and
//! saved type styles.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, choose, run_command, settle, text_layer, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::tools::Tool;
use photogon_core::LayerKind;
use photogon_core::doc::{PathCmd, TextSpec, WarpStyle};

fn spec(h: &App) -> TextSpec {
    let doc = &h.state().tab().unwrap().doc;
    match &doc.active_layer().unwrap().props.kind {
        LayerKind::Text(s) => (**s).clone(),
        _ => panic!("the active layer is not text"),
    }
}

fn texts(h: &App) -> Vec<String> {
    h.state()
        .tab()
        .unwrap()
        .doc
        .layers()
        .filter_map(|l| match &l.props.kind {
            LayerKind::Text(s) => Some(s.text.clone()),
            _ => None,
        })
        .collect()
}

fn click(h: &mut App, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(label).click();
    h.run_steps(3);
}

#[test]
fn type_commands_are_greyed_out_without_text() {
    let h = with_document(200, 100);
    for c in [
        Command::TextWarp,
        Command::TextAttachPath,
        Command::TextToShape,
        Command::TextToWorkPath,
        Command::TextToParagraph,
    ] {
        assert!(!c.enabled(h.state()), "{c:?} needs a text layer");
    }
    assert!(Command::FindReplaceText.enabled(h.state()));
    assert!(Command::CheckSpelling.enabled(h.state()));
}

#[test]
fn text_converts_to_a_shape_and_to_a_work_path() {
    let mut h = with_document(300, 200);
    text_layer(&mut h, (30.0, 100.0), "Hi");
    run_command(&mut h, Command::TextToWorkPath);
    let doc = &h.state().tab().unwrap().doc;
    assert_eq!(doc.paths.len(), 1);
    assert!(!doc.paths[0].is_empty());
    assert!(matches!(
        doc.active_layer().unwrap().props.kind,
        LayerKind::Text(_)
    ));
    run_command(&mut h, Command::TextToShape);
    let doc = &h.state().tab().unwrap().doc;
    assert!(
        matches!(doc.active_layer().unwrap().props.kind, LayerKind::Shape(_)),
        "the text became a shape"
    );
    // Both are one undo step each.
    assert_eq!(h.state().tab().unwrap().history.applied(), 3);
}

#[test]
fn text_attaches_to_the_current_path_and_comes_off_again() {
    let mut h = with_document(300, 200);
    text_layer(&mut h, (30.0, 100.0), "Along");
    {
        let tab = h.state_mut().tab_mut().unwrap();
        let mut path = photogon_core::doc::PenPath::default();
        path.subpaths.push(photogon_core::doc::SubPath {
            anchors: vec![
                photogon_core::doc::Anchor::corner([10.0, 150.0]),
                photogon_core::doc::Anchor::corner([280.0, 60.0]),
            ],
            closed: false,
            op: None,
        });
        tab.doc.paths.push(path);
    }
    assert!(Command::TextAttachPath.enabled(h.state()));
    run_command(&mut h, Command::TextAttachPath);
    let on = spec(&h).on_path.expect("attached");
    assert!(matches!(on.commands[0], PathCmd::Move(_)));
    run_command(&mut h, Command::TextDetachPath);
    assert!(spec(&h).on_path.is_none());
}

#[test]
fn warp_text_sets_a_style_and_bend() {
    let mut h = with_document(300, 200);
    text_layer(&mut h, (30.0, 100.0), "Bent");
    run_command(&mut h, Command::TextWarp);
    h.run_steps(4);
    // The drop-down shows its current choice; clicking it lists the styles.
    h.get_by_role_and_label(egui::Role::ComboBox, "Style")
        .click();
    settle(&mut h);
    click(&mut h, WarpStyle::Wave.label());
    click(&mut h, "OK");
    // The bent text is drawn in the background.
    settle(&mut h);
    let w = spec(&h).warp.expect("a warp");
    assert_eq!(w.style, WarpStyle::Wave);
    assert!(w.bend != 0.0);
}

#[test]
fn find_and_replace_changes_every_text_layer_in_one_step() {
    let mut h = with_document(400, 300);
    text_layer(&mut h, (20.0, 60.0), "red and red");
    text_layer(&mut h, (20.0, 160.0), "a red car");
    let steps = h.state().tab().unwrap().history.applied();
    run_command(&mut h, Command::FindReplaceText);
    h.get_by_label("Find").focus();
    h.run_steps(2);
    h.get_by_label("Find").type_text("red");
    h.run_steps(3);
    h.get_by_label("Replace with").focus();
    h.run_steps(2);
    h.get_by_label("Replace with").type_text("blue");
    h.run_steps(3);
    assert!(h.query_by_label_contains("3 matches").is_some());
    h.get_by_label("Replace All").click();
    settle(&mut h);
    let mut found = texts(&h);
    found.sort();
    assert_eq!(found, vec!["a blue car", "blue and blue"]);
    assert_eq!(h.state().tab().unwrap().history.applied(), steps + 1);
    assert!(h.state().dialog.is_none());
}

#[test]
fn check_spelling_changes_ignores_and_adds_words() {
    let mut h = with_document(400, 300);
    text_layer(&mut h, (20.0, 60.0), "A quick brwn fox");
    run_command(&mut h, Command::CheckSpelling);
    h.run_steps(3);
    assert!(h.query_by_label("brwn").is_some(), "the typo is shown");
    h.get_by_label("Change").click();
    settle(&mut h);
    let fixed = texts(&h).remove(0);
    assert_ne!(fixed, "A quick brwn fox", "the word changed: {fixed}");
    assert!(!fixed.contains("brwn"));
    // Nothing left to fix.
    h.run_steps(3);
    assert!(h.query_by_label_contains("No misspelled words").is_some());
    h.get_by_label("Done").click();
    settle(&mut h);

    text_layer(&mut h, (20.0, 160.0), "Photogon zzyzx");
    run_command(&mut h, Command::CheckSpelling);
    h.run_steps(3);
    h.get_by_label("Add to dictionary").click();
    h.run_steps(3);
    h.get_by_label("Ignore").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("No misspelled words").is_some());
}

#[test]
fn a_glyph_is_inserted_where_the_caret_is() {
    let mut h = with_document(300, 200);
    choose(&mut h, Tool::Text);
    common::drag(&mut h, (30.0, 100.0), (30.0, 100.0));
    h.run_steps(4);
    drop(h.state().fonts.library());
    common::only_panel(&mut h, photogon::workspace::layout::PanelId::Glyphs);
    h.run_steps(4);
    click(&mut h, "!  U+0021");
    assert_eq!(spec(&h).text, "!");
}

#[test]
fn saved_styles_apply_to_other_text() {
    let mut h = with_document(300, 200);
    text_layer(&mut h, (20.0, 60.0), "first");
    use photogon::workspace::layout::PanelId as P;
    common::only_panels(&mut h, &[P::Character, P::TypeStyles]);
    click(&mut h, "U");
    click(&mut h, "Save character style");
    assert_eq!(h.state().type_styles.characters.len(), 1);
    text_layer(&mut h, (20.0, 140.0), "second");
    // New text starts with the settings used last, as in Photoshop.
    assert_eq!(spec(&h).filled_at(0).underline, Some(true));
    click(&mut h, "U");
    assert_eq!(spec(&h).filled_at(0).underline, Some(false));
    click(&mut h, "Character style 1");
    assert_eq!(spec(&h).filled_at(0).underline, Some(true));
}

#[test]
fn the_font_list_can_be_searched() {
    let mut h = with_document(300, 200);
    drop(h.state().fonts.library());
    choose(&mut h, Tool::Text);
    h.run_steps(3);
    click(&mut h, "Font");
    h.run_steps(3);
    h.get_by_label("Search fonts").focus();
    h.run_steps(2);
    h.get_by_label("Search fonts").type_text("qqqqzz");
    h.run_steps(3);
    assert!(h.query_by_label_contains("No font matches").is_some());
}
