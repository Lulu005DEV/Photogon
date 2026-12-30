//! 0.3 Phase 16: tidying the layer list, and the kinds of file Save As lists.

#![allow(clippy::unwrap_used)]

mod common;

use common::{App, run_command, settle, text_layer, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command as C;
use photogon::dialogs::PrefsPage;
use photogon_core::io::SaveKind;

fn names(h: &App) -> Vec<String> {
    let doc = &h.state().tab().unwrap().doc;
    let rows = doc.rows();
    rows.iter()
        .map(|r| doc.layer(r.id).unwrap().props.name.clone())
        .collect()
}

#[test]
fn layers_are_renamed_and_emptied_after_a_look_at_the_list() {
    let mut h = with_document(300, 200);
    text_layer(&mut h, (40.0, 60.0), "Big sale today");
    let id = h.state().tab().unwrap().doc.active.unwrap();
    h.state_mut().tab_mut().unwrap().edit("Name Change", |d| {
        d.layer_mut(id).unwrap().props.name = "Text 1".into();
    });
    run_command(&mut h, C::NewLayer);
    let before = names(&h);
    run_command(&mut h, C::TidyLayers);
    assert_eq!(names(&h), before, "nothing yet");
    assert!(h.query_by_label("New name of Text 1").is_some());
    let empty = format!("Remove {}", before[0]);
    assert!(h.query_by_label(&empty).is_some());
    h.get_by_label("OK").click();
    settle(&mut h);
    let after = names(&h);
    assert_eq!(after.len(), before.len() - 1);
    assert_eq!(after[0], "Big sale today");
    run_command(&mut h, C::Undo);
    assert_eq!(names(&h), before, "one step");
}

#[test]
fn the_kinds_of_file_are_hidden_and_moved_in_preferences() {
    let mut h = with_document(100, 100);
    h.state_mut().open_preferences(PrefsPage::FileHandling);
    settle(&mut h);
    let name = SaveKind::ALL[0].filter().0;
    h.get_by_label(&format!("Move {name} down")).click();
    settle(&mut h);
    let psb = SaveKind::Psb.filter().0;
    h.get_by_label(psb).click();
    settle(&mut h);
    let list = h.state().settings.save_formats.listed();
    assert_eq!(list[..2], [SaveKind::Psd, SaveKind::Project]);
    assert!(!list.contains(&SaveKind::Psb));
}
