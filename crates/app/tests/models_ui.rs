//! 0.3 Phase 21: the offer to download a model, and what happens without
//! one or with a damaged one. The models themselves are tested in
//! `photogon-ai`.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::PathBuf;

use common::{App, click, run_command, settle};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::models::Models;
use photogon_ai::Model;

/// A picture with a dark ball in the middle, and a folder without models.
fn ball(name: &str) -> (App, PathBuf) {
    let mut h = common::with_document(120, 90);
    let dir = std::env::temp_dir().join(format!("photogon-models-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let app = h.state_mut();
    app.models = Models::in_folder(Some(dir.clone()));
    let doc = &mut app.tab_mut().unwrap().doc;
    let (id, all) = (doc.active.unwrap(), doc.canvas());
    let color = |i: i32| {
        let (x, y) = ((i % 120 - 60) as f32, (i / 120 - 45) as f32);
        let v = if x.hypot(y) < 22.0 { 0.1 } else { 0.85 };
        [v, v, v, 1.0]
    };
    let px: Vec<[f32; 4]> = (0..120 * 90).map(color).collect();
    doc.layer_mut(id).unwrap().write_canvas(all, &px);
    settle(&mut h);
    (h, dir)
}

fn selected(h: &App) -> bool {
    h.state().tab().unwrap().doc.selection.is_some()
}

/// A file of the right size that is not the model.
fn fake(dir: &std::path::Path, model: Model) {
    for part in model.about().parts {
        let file = std::fs::File::create(dir.join(part.name)).unwrap();
        file.set_len(part.size).unwrap();
    }
}

#[test]
fn not_now_goes_on_without_the_model_and_does_not_ask_twice() {
    let (mut h, dir) = ball("later");
    run_command(&mut h, Command::SelectSubject);
    assert!(h.state().dialog.is_some(), "it asks first");
    assert!(h.query_by_label("Download BiRefNet lite?").is_some());
    assert!(h.query_by_label("224 MB").is_some());
    click(&mut h, "Not Now");
    settle(&mut h);
    assert!(selected(&h), "the old way");
    run_command(&mut h, Command::Deselect);
    run_command(&mut h, Command::SelectSubject);
    assert!(h.state().dialog.is_none());
    settle(&mut h);
    assert!(selected(&h));
    // Another model is another question.
    run_command(&mut h, Command::SelectSky);
    assert!(h.query_by_label("Download EfficientSAM?").is_some());
    click(&mut h, "Don't ask again");
    click(&mut h, "Not Now");
    settle(&mut h);
    assert!(!h.state().settings.models.ask);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sky_replacement_asks_first_and_then_opens() {
    let (mut h, dir) = ball("sky");
    run_command(&mut h, Command::SkyReplacement);
    assert!(h.query_by_label("Download EfficientSAM?").is_some());
    click(&mut h, "Not Now");
    settle(&mut h);
    assert!(h.query_by_label("Sunset").is_some(), "the dialog itself");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn escape_calls_the_whole_thing_off() {
    let (mut h, dir) = ball("escape");
    run_command(&mut h, Command::SelectSubject);
    assert!(h.state().dialog.is_some());
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(
        h.state().dialog.is_none() && !selected(&h),
        "nothing was done"
    );
    run_command(&mut h, Command::SelectSubject);
    assert!(h.state().dialog.is_some(), "it asks again");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_damaged_model_gives_way_to_the_old_way_and_says_so() {
    let (mut h, dir) = ball("damaged");
    fake(&dir, Model::Subject);
    h.state_mut().models = Models::in_folder(Some(dir.clone()));
    assert!(h.state().model(Model::Subject).is_some());
    run_command(&mut h, Command::SelectSubject);
    settle(&mut h);
    assert!(selected(&h));
    let said = &h.state().status;
    assert!(said.contains("Done without the model"), "{said}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_names_and_the_switch_follow_the_models() {
    let (mut h, dir) = ball("names");
    let name = |h: &App| {
        h.state()
            .plain_name("Subject (basic)", Some(Model::Subject))
    };
    assert_eq!(name(&h), "Subject (basic)");
    fake(&dir, Model::Subject);
    h.state_mut().models = Models::in_folder(Some(dir.clone()));
    assert_eq!(name(&h), "Subject");
    h.state_mut().settings.models.on = false;
    assert_eq!(name(&h), "Subject (basic)");
    run_command(&mut h, Command::SelectSubject);
    assert!(h.state().dialog.is_none(), "switched off, nothing is asked");
    settle(&mut h);
    h.state_mut().settings.models.on = true;
    // Removing it in Preferences.
    h.state_mut()
        .open_preferences(photogon::dialogs::PrefsPage::Models);
    settle(&mut h);
    assert!(h.query_by_label("Remove BiRefNet lite").is_some());
    click(&mut h, "Remove BiRefNet lite");
    assert!(!h.state().models.is_here(Model::Subject));
    assert!(h.query_by_label("Download BiRefNet lite").is_some());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(dir).unwrap();
}
