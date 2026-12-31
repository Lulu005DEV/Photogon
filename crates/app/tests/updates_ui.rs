//! Looking for a new version and downloading it, from a small server that
//! stands in for GitHub.

#![allow(clippy::unwrap_used)]

mod common;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Duration;

use common::{App, run_command, temp_path, with_document};
use egui_kittest::kittest::Queryable;
use photogon::commands::Command;
use photogon::settings::Config;
use photogon::updates::Place;

/// The new "program", and its fingerprint.
const NEW: &[u8] = b"a new version of Photogon";
const PRINT: &str = "60fc684ef87ab4d5d80bff7a756e73802cd74435f00de9996b90a41fa2ce8143";

/// Answers every request until the test ends. `print` is what it says the
/// file's fingerprint is.
fn server(version: &str, print: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let home = format!("http://{}", listener.local_addr().unwrap());
    let name = format!("photogon_{version}_x86_64.AppImage");
    let answer = format!(
        r#"{{"tag_name": "v{version}", "assets": [{{"name": "{name}", "size": {},
            "digest": "sha256:{print}", "browser_download_url": "{home}/file"}}]}}"#,
        NEW.len()
    );
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut asked = [0; 2048];
            let n = stream.read(&mut asked).unwrap();
            let file = asked[..n].starts_with(b"GET /file");
            let body = if file { NEW } else { answer.as_bytes() };
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
        }
    });
    home
}

/// Photogon as an AppImage in a folder of its own, asking that server.
fn app(name: &str, home: &str) -> (App, PathBuf, PathBuf) {
    let dir = temp_path(&format!("updates-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("Photogon.AppImage");
    std::fs::write(&image, "the old one").unwrap();
    let mut h = with_document(60, 40);
    h.state_mut().config = Some(Config::in_dir(dir.join("settings")));
    h.state_mut().updates.place = Some(Place::AppImage(image.clone()));
    h.state_mut().updates.from = Some(home.to_owned());
    (h, dir, image)
}

/// Waits for something to show.
fn wait(h: &mut App, label: &str) {
    for _ in 0..200 {
        h.step();
        if h.query_by_label(label).is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("{label} did not show; the status is {:?}", h.state().status);
}

fn press(h: &mut App, label: &str) {
    // The message keeps its corner when its size changes, a frame later.
    h.step();
    h.step();
    h.get_by_label(label).click();
    h.step();
    h.step();
}

#[test]
fn a_new_version_is_offered_downloaded_and_checked() {
    let (mut h, dir, image) = app("good", &server("99.0.0", PRINT));
    run_command(&mut h, Command::CheckForUpdates);
    wait(&mut h, "Photogon 99.0.0 is out");
    press(&mut h, "Update");
    wait(&mut h, "Photogon 99.0.0 is ready");
    let file = dir.join("settings/updates/photogon_99.0.0_x86_64.AppImage");
    assert_eq!(std::fs::read(file).unwrap(), NEW);
    // Nothing is replaced before the person says so.
    assert_eq!(std::fs::read(image).unwrap(), b"the old one");
    press(&mut h, "Later");
    assert!(h.query_by_label("Photogon 99.0.0 is ready").is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_with_another_fingerprint_is_thrown_away() {
    let (mut h, dir, _) = app("wrong", &server("99.0.0", &"0".repeat(64)));
    run_command(&mut h, Command::CheckForUpdates);
    wait(&mut h, "Photogon 99.0.0 is out");
    press(&mut h, "Update");
    wait(&mut h, "Photogon 99.0.0 is out");
    for _ in 0..200 {
        h.step();
        if h.state().status.contains("not downloaded") {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(
        h.state().status.contains("not downloaded"),
        "{}",
        h.state().status
    );
    let left = std::fs::read_dir(dir.join("settings/updates")).unwrap();
    assert_eq!(left.count(), 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_skipped_version_is_not_offered_again_unless_asked_for() {
    let (mut h, dir, _) = app("skip", &server("99.0.0", PRINT));
    run_command(&mut h, Command::CheckForUpdates);
    wait(&mut h, "Photogon 99.0.0 is out");
    press(&mut h, "Skip This Version");
    assert_eq!(h.state().settings.updates.skipped, "99.0.0");
    assert!(h.query_by_label("Photogon 99.0.0 is out").is_none());
    run_command(&mut h, Command::CheckForUpdates);
    wait(&mut h, "Photogon 99.0.0 is out");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_newest_version_says_that_it_is() {
    let (mut h, dir, _) = app("newest", &server("0.0.1", PRINT));
    run_command(&mut h, Command::CheckForUpdates);
    for _ in 0..200 {
        h.step();
        if h.state().status.contains("is the newest version") {
            std::fs::remove_dir_all(dir).unwrap();
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("{}", h.state().status);
}
