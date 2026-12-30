//! 0.2 Phase 1: the settings file and remappable shortcuts.

#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicU32, Ordering};

use egui::{Key, KeyboardShortcut, Modifiers};
use photogon::commands::Command;
use photogon::settings::{
    Config, Keymap, LookPrefs, RECENT_MAX, Settings, decode, encode, survives_saving,
};
use photogon::theme::Shade;

fn scratch() -> Config {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("photogon-settings-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Config::in_dir(dir)
}

const CTRL_ALT: Modifiers = Modifiers::COMMAND.plus(Modifiers::ALT);

#[test]
fn every_default_shortcut_survives_the_settings_file() {
    for &command in Command::ALL {
        for shortcut in command.shortcuts() {
            assert!(
                survives_saving(shortcut),
                "{} has a shortcut that cannot be saved: {}",
                command.label(),
                encode(shortcut)
            );
        }
    }
}

#[test]
fn shortcut_text_is_readable_and_reversible() {
    let s = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::D);
    assert_eq!(encode(&s), "Ctrl+Shift+D");
    assert_eq!(decode("Ctrl+Shift+D"), Some(s));
    assert_eq!(decode("Ctrl+NoSuchKey"), None);
}

#[test]
fn a_remapped_shortcut_is_saved_and_restored() {
    let mut keys = Keymap::default();
    let new = KeyboardShortcut::new(CTRL_ALT, Key::U);
    assert_eq!(keys.assign(Command::Undo, Some(new)), None);
    let saved = keys.to_saved();
    assert_eq!(saved.len(), 1, "only the change is stored");
    let back = Keymap::from_saved(&saved);
    assert_eq!(back.shortcuts(Command::Undo), &[new]);
    assert_eq!(back.shortcuts(Command::Redo), Command::Redo.shortcuts());
}

#[test]
fn taking_a_used_shortcut_removes_it_from_the_other_command() {
    let mut keys = Keymap::default();
    let undo = keys.first(Command::Undo).copied().unwrap();
    let taken = keys.assign(Command::Redo, Some(undo));
    assert_eq!(taken, Some(Command::Undo));
    assert!(keys.shortcuts(Command::Undo).is_empty());
    keys.reset(Command::Undo);
    assert_eq!(keys.conflict(&undo, Command::Undo), Some(Command::Redo));
}

#[test]
fn settings_round_trip_through_the_file() {
    let config = scratch();
    let mut settings = Settings {
        look: LookPrefs {
            theme: Shade::Lightest,
            ..LookPrefs::default()
        },
        history_limit: 42,
        autosave_minutes: 9,
        ..Settings::default()
    };
    settings.remember(std::path::Path::new("/tmp/a.photogon"));
    settings.tools.brush.size = 77.0;
    settings.save(&config).unwrap();
    let (back, note) = Settings::load(&config);
    assert!(note.is_none());
    assert_eq!(back.to_json(), settings.to_json());
    assert_eq!(back.tools.brush.size, 77.0);
}

#[test]
fn a_missing_file_means_defaults() {
    let (settings, note) = Settings::load(&scratch());
    assert!(note.is_none());
    assert_eq!(settings.to_json(), Settings::default().to_json());
}

#[test]
fn a_damaged_file_is_kept_aside_and_reported() {
    let config = scratch();
    std::fs::create_dir_all(config.dir()).unwrap();
    std::fs::write(config.settings_file(), "{ not json").unwrap();
    let (settings, note) = Settings::load(&config);
    assert!(note.is_some_and(|n| n.contains("settings.json.bad")));
    assert_eq!(settings.history_limit, Settings::default().history_limit);
    assert!(config.dir().join("settings.json.bad").exists());
    assert!(!config.settings_file().exists());
}

#[test]
fn a_file_with_only_some_settings_still_loads() {
    let config = scratch();
    std::fs::create_dir_all(config.dir()).unwrap();
    std::fs::write(
        config.settings_file(),
        r#"{"history_limit": 33, "future_option": 1}"#,
    )
    .unwrap();
    let (settings, note) = Settings::load(&config);
    assert!(note.is_none());
    assert_eq!(settings.history_limit, 33);
    assert_eq!(
        settings.autosave_minutes,
        Settings::default().autosave_minutes
    );
}

#[test]
fn out_of_range_values_are_pulled_back() {
    let config = scratch();
    std::fs::create_dir_all(config.dir()).unwrap();
    let text = r#"{"ui_scale": 70.0, "history_limit": 1, "autosave_minutes": 99999}"#;
    std::fs::write(config.settings_file(), text).unwrap();
    let (settings, _) = Settings::load(&config);
    assert_eq!(settings.ui_scale, 2.0);
    assert_eq!(settings.history_limit, 5);
    assert_eq!(settings.autosave_minutes, 120);
}

#[test]
fn unknown_commands_in_the_file_are_ignored() {
    let mut saved = std::collections::BTreeMap::new();
    saved.insert("NoSuchCommand".to_owned(), vec!["Ctrl+Q".to_owned()]);
    saved.insert("Undo".to_owned(), vec!["Ctrl+NoSuchKey".to_owned()]);
    let keys = Keymap::from_saved(&saved);
    assert!(
        keys.shortcuts(Command::Undo).is_empty(),
        "unreadable keys are dropped"
    );
    assert_eq!(keys.shortcuts(Command::Redo), Command::Redo.shortcuts());
}

#[test]
fn the_recent_list_has_no_repeats_and_a_limit() {
    let mut settings = Settings::default();
    for i in 0..30 {
        settings.remember(std::path::Path::new(&format!("/tmp/{i}.photogon")));
    }
    settings.remember(std::path::Path::new("/tmp/5.photogon"));
    assert_eq!(settings.recent.len(), RECENT_MAX);
    assert_eq!(
        settings.recent[0],
        std::path::PathBuf::from("/tmp/5.photogon")
    );
    let repeats = settings
        .recent
        .iter()
        .filter(|p| p.ends_with("5.photogon"))
        .count();
    assert_eq!(repeats, 1);
}
