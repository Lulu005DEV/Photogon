//! Downloads for real. They need the internet, so they only run when asked:
//! `cargo test -p photogon-ai --test fetching -- --ignored`.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::time::Duration;

use photogon_ai::fetch::{self, Failed, Progress};
use photogon_ai::{Model, Store};

#[test]
#[ignore = "downloads 41 MB"]
fn a_model_comes_down_in_two_goes_and_is_checked() {
    let dir = std::env::temp_dir().join(format!("photogon-fetch-{}", std::process::id()));
    let store = Store::new(&dir);
    let progress = Arc::new(Progress::default());
    let watched = progress.clone();
    // Stopped as soon as something has come.
    let stopper = std::thread::spawn(move || {
        while watched.done() < 2_000_000 {
            std::thread::sleep(Duration::from_millis(5));
        }
        watched.stop();
    });
    let first = fetch::model(&store, Model::Object, &progress);
    stopper.join().unwrap();
    assert!(matches!(first, Err(Failed::Stopped)), "{first:?}");
    assert!(!store.has(Model::Object));
    let begun = progress.done();
    let progress = Progress::default();
    fetch::model(&store, Model::Object, &progress).unwrap();
    assert!(begun > 0 && progress.done() == Model::Object.size());
    assert!(store.has(Model::Object));
    store.remove(Model::Object).unwrap();
    assert!(!store.has(Model::Object));
    std::fs::remove_dir_all(dir).unwrap();
}
