//! Batch, Image Processor and droplets through the window.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::{App, FixedPicker, frames, run_command, with_document};
use egui_kittest::kittest::{NodeT, Queryable};
use photogon::automate::{cli, droplet};
use photogon::commands::Command;
use photogon::dialogs::Dialog;
use photogon_core::automate::{Action, Job, JobFile, Output, Step, Target};
use photogon_core::io::{self, ExportFormat};
use photogon_core::{Document, adjust::Adjustment};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-batch-ui-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn picture(path: &Path, w: u32, h: u32) {
    let doc = Document::new(w, h, Some([255, 0, 0, 255]));
    io::export(&doc, path, ExportFormat::Png).unwrap();
}

/// Steps until the window shows `label`, which a background run takes a
/// moment to reach.
fn wait_for(h: &mut App, label: &str) {
    for _ in 0..2000 {
        h.step();
        if h.query_by_label_contains(label).is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("never saw {label:?}");
}

fn open(h: &mut App, command: Command, source: &Path) {
    run_command(h, command);
    frames(h);
    h.state_mut().picker = Box::new(FixedPicker(source.to_owned()));
    h.get_by_label("Choose Folder…").click();
    frames(h);
}

#[test]
fn a_batch_runs_an_action_on_every_picture_and_reports() {
    let dir = folder("batch");
    picture(&dir.join("a.png"), 40, 20);
    picture(&dir.join("b.png"), 60, 30);
    let mut h = with_document(20, 20);
    h.state_mut().settings.actions.push(Action {
        name: "Invert".into(),
        description: String::new(),
        steps: vec![Step::Adjust(Adjustment::Invert)],
    });
    open(&mut h, Command::Batch, &dir);
    h.get_by_label("2 pictures found.");
    if let Some(Dialog::Batch(d)) = &mut h.state_mut().dialog {
        d.action = Some(0);
        d.destination = Some(dir.join("out"));
    }
    frames(&mut h);
    h.get_by_label("Run").click();
    wait_for(&mut h, "Batch: finished");
    assert!(
        h.query_by_label_contains("2 file(s) processed, 2 written")
            .is_some()
    );
    for name in ["a.png", "b.png"] {
        let doc = io::open(&dir.join("out").join(name)).unwrap().doc;
        assert_eq!(doc.active_layer().unwrap().pixel8(1, 1), [0, 255, 255, 255]);
    }
    frames(&mut h);
    h.get_by_label("Close").click();
    frames(&mut h);
    assert!(h.state().dialog.is_none());
    // The open document was not touched.
    assert_eq!(h.state().tab().unwrap().doc.width, 20);
}

#[test]
fn the_image_processor_writes_each_kind_in_its_own_folder() {
    let dir = folder("processor");
    picture(&dir.join("big.png"), 400, 200);
    let mut h = with_document(20, 20);
    open(&mut h, Command::ImageProcessor, &dir);
    h.get_by_label("Save as PNG").click();
    frames(&mut h);
    if let Some(Dialog::Batch(d)) = &mut h.state_mut().dialog {
        d.fit_width = 100;
        d.fit_height = 100;
    }
    frames(&mut h);
    h.get_by_label("Run").click();
    wait_for(&mut h, "Image Processor: finished");
    let jpeg = io::open(&dir.join("JPEG/big.jpg")).unwrap().doc;
    assert_eq!((jpeg.width, jpeg.height), (100, 50));
    assert!(dir.join("PNG/big.png").exists());
    assert!(!dir.join("TIFF").exists());
}

#[test]
fn run_waits_for_pictures_and_a_kind_of_file() {
    let dir = folder("empty");
    let mut h = with_document(20, 20);
    run_command(&mut h, Command::ImageProcessor);
    frames(&mut h);
    // Nothing chosen yet: Run is off.
    assert!(
        h.query_by_label("Run")
            .unwrap()
            .accesskit_node()
            .is_disabled()
    );
    h.state_mut().picker = Box::new(FixedPicker(dir));
    h.get_by_label("Choose Folder…").click();
    frames(&mut h);
    h.get_by_label("No pictures Photogon can open were found there.");
}

#[test]
fn a_droplet_is_a_launcher_and_a_job_that_runs_without_a_window() {
    let dir = folder("droplet");
    picture(&dir.join("x.png"), 30, 30);
    let mut h = with_document(20, 20);
    open(&mut h, Command::Batch, &dir);
    let launcher = dir.join(format!("Shrink.{}", droplet::EXTENSION));
    h.state_mut().picker = Box::new(FixedPicker(launcher.clone()));
    h.get_by_label("Create Droplet (untested)…").click();
    frames(&mut h);
    let text = std::fs::read_to_string(&launcher).unwrap();
    if cfg!(windows) {
        assert!(
            text.contains("--droplet \"%~dp0Shrink.droplet.json\" %*"),
            "{text}"
        );
        assert!(
            text.contains("\r\n"),
            "a batch file wants Windows line endings"
        );
    } else {
        assert!(text.starts_with("#!/bin/sh\n"), "{text}");
        assert!(text.contains("--droplet \"$(dirname \"$0\")/Shrink.droplet.json\" \"$@\""));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&launcher).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "the script can be run");
        }
    }
    let job_file = dir.join("Shrink.droplet.json");
    let job = JobFile::from_json(&std::fs::read_to_string(&job_file).unwrap())
        .unwrap()
        .job;
    assert_eq!(job.outputs.len(), 1);
    // What the launcher runs: the job on the dropped pictures, no window.
    let args: Vec<PathBuf> = [
        "--droplet",
        job_file.to_str().unwrap(),
        "--quiet",
        dir.to_str().unwrap(),
    ]
    .map(PathBuf::from)
    .into();
    let command = cli::parse(&args).unwrap();
    assert!(cli::run(&command));
    assert!(dir.join("x 2.png").exists(), "never over the original");
    assert!(dir.join("Shrink.droplet.log.txt").exists());
}

#[test]
fn droplets_refuse_names_the_command_interpreter_would_misread() {
    let dir = folder("badname");
    let job = Job {
        outputs: vec![Output::new(Target::Psd)],
        ..Job::default()
    };
    let exe = Path::new("C:\\Programs\\photogon.exe");
    assert!(droplet::create(&job, &dir.join("50%.cmd"), exe).is_err());
    assert!(droplet::create(&job, &dir.join("a&b.cmd"), exe).is_err());
    assert!(droplet::create(&Job::default(), &dir.join("ok.cmd"), exe).is_err());
    assert!(droplet::create(&job, &dir.join("ok.cmd"), exe).is_ok());
    // A job file that is not one, or a droplet with nothing dropped, fails plainly.
    let bad = cli::Command {
        job: dir.join("nothing.json"),
        inputs: vec![dir.clone()],
        quiet: true,
    };
    assert!(!cli::run(&bad));
}
