//! Things left over from when the program was called Lamina (0.1.0): its
//! project files, its settings folder and its recovery files must still work.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use common::{App, settle, temp_path, with_document};
use egui::{Key, Modifiers};
use photogon::files::{FilePicker, Filter};
use photogon::recovery;
use photogon::settings::Config;
use photogon::settings::legacy::migrate;
use photogon_core::io;

const OLD_PROJECT: &[u8] = include_bytes!("../../core/tests/fixtures/project-0.1.0.lamina");

fn scratch(tag: &str) -> PathBuf {
    let dir = temp_path(tag);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn the_old_settings_folder_is_copied_once_and_left_in_place() {
    let old = scratch("old-settings");
    let new = scratch("new-settings");
    put(&old.join("settings.json"), "{\"brightness\":0.3}");
    put(&old.join("recovery/a-tab1.lamina"), "x");
    put(&old.join("brushes/b.json"), "{}");
    assert!(migrate(&old, &new).unwrap());
    assert_eq!(
        std::fs::read_to_string(new.join("settings.json")).unwrap(),
        "{\"brightness\":0.3}"
    );
    assert!(new.join("recovery/a-tab1.lamina").exists());
    assert!(new.join("brushes/b.json").exists());
    assert!(
        old.join("settings.json").exists(),
        "the old folder stays as a backup"
    );
    // A second start, with changed settings, must not copy over them.
    put(&new.join("settings.json"), "{\"brightness\":0.9}");
    assert!(!migrate(&old, &new).unwrap());
    assert_eq!(
        std::fs::read_to_string(new.join("settings.json")).unwrap(),
        "{\"brightness\":0.9}"
    );
}

#[test]
fn nothing_is_copied_when_there_is_no_old_folder() {
    let new = scratch("new-only");
    assert!(!migrate(&scratch("no-old"), &new).unwrap());
    assert!(!new.exists());
}

#[test]
fn a_new_folder_that_already_exists_is_never_touched() {
    let old = scratch("old-2");
    let new = scratch("new-2");
    put(&old.join("settings.json"), "old");
    std::fs::create_dir_all(&new).unwrap();
    assert!(!migrate(&old, &new).unwrap());
    assert!(!new.join("settings.json").exists());
}

#[test]
fn recovery_finds_files_of_both_names() {
    let dir = scratch("recover-both");
    put(&dir.join("s1-tab1.photogon"), "x");
    put(&dir.join("s0-tab1.lamina"), "x");
    put(&dir.join("s0-tab1.json"), "{\"name\":\"Old picture\"}");
    put(&dir.join("notes.txt"), "not a recovery file");
    let found = recovery::scan(&dir);
    let names: Vec<_> = found.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(found.len(), 2, "{names:?}");
    assert!(names.contains(&"Old picture"));
}

fn open_old_file(path: &Path) -> App {
    std::fs::write(path, OLD_PROJECT).unwrap();
    let mut h = with_document(10, 10);
    let ctx = h.ctx.clone();
    h.state_mut().open_path(&ctx, path.to_owned());
    settle(&mut h);
    h
}

#[test]
fn a_0_1_0_project_opens_and_saves_back_to_the_same_file() {
    let path = temp_path("from-lamina.lamina");
    let mut h = open_old_file(&path);
    let tab = h.state().tab().unwrap();
    assert_eq!((tab.doc.width, tab.doc.height), (64, 48));
    assert_eq!(
        tab.path.as_deref(),
        Some(path.as_path()),
        "Save keeps the old file"
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    h.step();
    settle(&mut h);
    assert_ne!(
        std::fs::read(&path).unwrap(),
        OLD_PROJECT,
        "saved again, in the new version"
    );
    assert_eq!(io::open(&path).unwrap().doc.width, 64);
}

/// Remembers what Save As suggested and offered.
/// One question: the suggested name and every extension offered.
type Asked = (String, Vec<String>);

struct Spy(Arc<Mutex<Vec<Asked>>>);

impl FilePicker for Spy {
    fn open(&mut self, _: Option<&eframe::Frame>) -> Option<PathBuf> {
        None
    }

    fn save(&mut self, _: Option<&eframe::Frame>, name: &str, kinds: &[Filter]) -> Option<PathBuf> {
        let exts = kinds
            .iter()
            .flat_map(|k| k.1.iter().map(|e| (*e).to_owned()))
            .collect();
        self.0.lock().unwrap().push((name.to_owned(), exts));
        None
    }
}

#[test]
fn save_as_suggests_the_new_extension_even_for_an_old_file() {
    let path = temp_path("suggest.lamina");
    let mut h = open_old_file(&path);
    let seen = Arc::new(Mutex::new(Vec::new()));
    h.state_mut().picker = Box::new(Spy(seen.clone()));
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::S);
    h.step();
    settle(&mut h);
    let asked = seen.lock().unwrap();
    assert_eq!(asked.len(), 1, "Save As asked once");
    assert_eq!(asked[0].0, "suggest.photogon");
    assert!(asked[0].1.contains(&"photogon".to_owned()));
    assert!(
        !asked[0].1.contains(&"lamina".to_owned()),
        "new files are not offered the old name"
    );
}

fn vars(pairs: &[(&str, PathBuf)]) -> impl Fn(&str) -> Option<std::ffi::OsString> {
    let owned: Vec<(String, PathBuf)> = pairs
        .iter()
        .map(|(k, v)| ((*k).into(), v.clone()))
        .collect();
    move |name| {
        owned
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone().into_os_string())
    }
}

#[test]
fn start_up_copies_the_old_folder_found_by_the_same_rules() {
    let base = scratch("startup-ok");
    put(&base.join("lamina/settings.json"), "{\"brightness\":0.4}");
    let config = Config::from_vars(&vars(&[("XDG_CONFIG_HOME", base.clone())])).unwrap();
    assert_eq!(config.dir(), &base.join("photogon"));
    assert!(config.note().is_none());
    assert!(base.join("photogon/settings.json").exists());
}

#[test]
fn a_failed_copy_is_reported_and_leaves_no_half_folder() {
    let base = scratch("startup-fail");
    put(&base.join("lamina/settings.json"), "x");
    // A file where the temporary copy would go makes the copy fail.
    put(&base.join("photogon.copying"), "in the way");
    let config = Config::from_vars(&vars(&[("XDG_CONFIG_HOME", base.clone())])).unwrap();
    let note = config.note().expect("the user is told");
    assert!(note.contains("could not be copied"), "{note}");
    assert!(!base.join("photogon").exists(), "no half-copied folder");
    assert!(
        base.join("lamina/settings.json").exists(),
        "old folder kept"
    );
}

#[test]
fn an_explicit_folder_is_used_as_it_is_with_no_copying() {
    let base = scratch("startup-explicit");
    put(&base.join("lamina/settings.json"), "x");
    let own = base.join("mine");
    let config = Config::from_vars(&vars(&[
        ("PHOTOGON_CONFIG_DIR", own.clone()),
        ("XDG_CONFIG_HOME", base.clone()),
    ]))
    .unwrap();
    assert_eq!(config.dir(), &own);
    assert!(!own.exists());
}
