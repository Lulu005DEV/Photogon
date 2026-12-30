//! Edit > Color Settings, and what opening and pasting do with profiles. One
//! test, as the settings are one for the whole program.

mod common;

use common::{App, settle};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use photogon::color_settings::{ColorSettings, Policy};
use photogon::commands::Command;
use photogon_core::Document;
use photogon_core::cms::{Profile, Tone, working};
use photogon_core::io::{self, ExportFormat};

fn p3_file(name: &str) -> std::path::PathBuf {
    let mut doc = Document::new(20, 20, Some([200, 60, 40, 255]));
    assert!(doc.assign_profile(Some(&Profile::display_p3())).is_ok());
    let path = common::temp_path(name);
    assert!(io::export(&doc, &path, ExportFormat::Png).is_ok());
    path
}

fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

fn choose_in(h: &mut App, list: &str, entry: &str) {
    h.get_by_role_and_label(egui::Role::ComboBox, list).click();
    settle(h);
    click(h, entry);
}

fn shut(h: &mut App) {
    h.key_press(Key::Enter);
    settle(h);
}

#[test]
fn color_settings_decide_about_profiles() {
    let mut h = common::with_document(40, 40);
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::K);
    settle(&mut h);
    choose_in(&mut h, "Settings", "Coated Paper");
    shut(&mut h);
    assert_eq!(working().gray, Tone::Gain(15));
    assert_eq!(h.state().settings.color.name, "Coated Paper");
    // Another profile than the working one is asked about.
    let path = p3_file("asked.png");
    let ctx = h.ctx.clone();
    h.state_mut().open_path(&ctx, path.clone());
    settle(&mut h);
    click(&mut h, "Convert the colors to the working space");
    shut(&mut h);
    let doc = |h: &App| h.state().tab().map(|t| t.doc.clone());
    let name = |h: &App| doc(h).map(|d| d.profile().description());
    let wide = Profile::wide_gamut().description();
    assert_eq!(name(&h).as_deref(), Some(wide.as_str()));
    let _ = std::fs::remove_file(&path);
    // Pasting asks too, and can keep the numbers.
    common::run_command(&mut h, Command::SelectAll);
    common::run_command(&mut h, Command::Copy);
    let copied = doc(&h).and_then(|d| Some(d.active_layer()?.pixel8(4, 4)));
    h.state_mut().switch_to(0);
    settle(&mut h);
    common::run_command(&mut h, Command::Paste);
    click(&mut h, "Don't convert (the numbers stay the same)");
    shut(&mut h);
    let pasted = doc(&h).and_then(|d| Some(d.active_layer()?.pixel8(20, 20)));
    assert_eq!(pasted, copied);
    // Without questions the policy does it.
    let plain = ColorSettings {
        policies: [Policy::Off; 3],
        ..Default::default()
    };
    h.state_mut().use_color_settings(plain);
    let path = p3_file("off.png");
    h.state_mut().open_path(&ctx, path.clone());
    settle(&mut h);
    assert!(h.query_by_label("Embedded Profile Mismatch").is_none());
    assert!(doc(&h).is_some_and(|d| d.info.icc.is_none()));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_new_picture_says_that_it_is_srgb() {
    let mut h = common::harness();
    let made = photogon::dialogs::NewDocument::default().create([[0, 0, 0, 255], [255; 4]]);
    assert!(made.info.icc.is_some(), "tagged with the working space");
    assert!(made.profile().is_srgb());
    h.state_mut().new_untitled(made);
    common::settle(&mut h);
    let (bytes, _) = photogon_core::io::psd::to_bytes(&h.state().tab().unwrap().doc).unwrap();
    let back = photogon_core::io::psd::from_bytes(&bytes).unwrap().doc;
    assert!(back.info.icc.is_some(), "and so does the file");
}
