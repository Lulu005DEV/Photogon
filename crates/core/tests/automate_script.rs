//! Photogon scripts: what they can do, and what they cannot.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use photogon_core::Document;
use photogon_core::automate::{Run, Step, check_script, run_script};
use photogon_core::transform::Turn;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-script-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_text(source: &str, doc: &mut Document) -> Result<Vec<String>, String> {
    let (fonts, vars) = (
        common::shared_fonts(),
        BTreeMap::from([("who".to_owned(), "Ada".to_owned())]),
    );
    let with = Run {
        fonts: &fonts,
        vars: &vars,
        cancel: None,
    };
    run_script(source, doc, &with)
}

#[test]
fn scripts_edit_the_picture_and_read_variables() {
    let mut doc = Document::new(400, 200, Some([10, 10, 10, 255]));
    let notes = run_text(
        r#"
        if width() > 300 { fit(100, 100); }
        brightness_contrast(20, 0);
        log("hello " + variable("who") + " " + width() + "x" + height());
        "#,
        &mut doc,
    )
    .unwrap();
    assert_eq!((doc.width, doc.height), (100, 50));
    assert_eq!(notes, ["hello Ada 100x50"]);
    assert!(doc.active_layer().unwrap().pixel8(0, 0)[0] > 10);
}

#[test]
fn a_script_that_fails_leaves_the_picture_alone() {
    let mut doc = Document::new(40, 40, Some([9, 9, 9, 255]));
    let error = run_text("resize(10, 10); flatten(); nothing_here();", &mut doc).unwrap_err();
    assert!(error.contains("nothing_here"), "{error}");
    assert_eq!((doc.width, doc.height), (40, 40));
    assert!(run_text("set_visible(\"No such layer\", true);", &mut doc).is_err());
    assert!(run_text("variable(\"missing\")", &mut doc).is_err());
    assert!(check_script("let x = ;").is_err());
    assert!(check_script("let x = 1;").is_ok());
}

#[test]
fn scripts_cannot_reach_files_or_run_for_ever() {
    let mut doc = Document::new(8, 8, None);
    let dir = folder("script");
    std::fs::write(dir.join("other.rhai"), "fn evil() { 1 }").unwrap();
    let import = format!("import \"{}\" as other;", dir.join("other").display());
    assert!(
        run_text(&import, &mut doc).is_err(),
        "import must not read files"
    );
    assert!(run_text("eval(\"1 + 1\")", &mut doc).is_err());
    assert!(run_text("let a = []; for i in 0..1000000 { a.push(i); }", &mut doc).is_err());
    assert!(run_text("step(\"{\\\"Script\\\":\\\"log(1)\\\"}\")", &mut doc).is_err());
    // Cancelling stops a script that never ends.
    let (fonts, vars) = (common::shared_fonts(), BTreeMap::new());
    let cancel = Arc::new(AtomicBool::new(true));
    let with = Run {
        fonts: &fonts,
        vars: &vars,
        cancel: Some(cancel),
    };
    let error = run_script("loop { }", &mut doc, &with).unwrap_err();
    assert!(error.contains("stopped"), "{error}");
}

#[test]
fn a_script_can_run_any_recorded_step_as_text() {
    let mut doc = Document::new(30, 20, Some([200, 40, 40, 255]));
    let json = serde_json::to_string(&Step::Turn(Turn::Clockwise)).unwrap();
    let source = format!("step({json:?});");
    run_text(&source, &mut doc).unwrap();
    assert_eq!((doc.width, doc.height), (20, 30));
}
