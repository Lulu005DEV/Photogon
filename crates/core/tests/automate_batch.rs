//! Running a job over many files.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::automate::{folder, job, picture, pixel};
use photogon_core::automate::{Clash, Destination, Job, Output, Step, Target, collect, run_batch};
use photogon_core::io::{self, ExportFormat};

#[test]
fn a_batch_writes_every_output_and_one_bad_file_does_not_stop_it() {
    let dir = folder("batch");
    picture(&dir.join("a.png"), 40, 20, [255, 0, 0]);
    picture(&dir.join("b.png"), 60, 30, [0, 0, 255]);
    std::fs::write(dir.join("broken.png"), b"not a picture").unwrap();
    let files = collect(std::slice::from_ref(&dir), false);
    assert_eq!(files.len(), 3);
    let cancel = Arc::new(AtomicBool::new(false));
    let mut seen = Vec::new();
    let report = run_batch(
        &job(),
        &files,
        &common::shared_fonts(),
        &cancel,
        &mut |done, total, _| {
            seen.push((done, total));
        },
    );
    assert_eq!(report.failed(), 1, "{}", report.to_text());
    assert_eq!(report.written(), 4);
    assert_eq!(seen.first(), Some(&(0, 3)));
    assert_eq!(seen.last(), Some(&(3, 3)));
    let small = io::open(&dir.join("PNG/a.png")).unwrap().doc;
    assert_eq!((small.width, small.height), (20, 10));
    assert_eq!(pixel(&dir.join("PNG/a.png")), [0, 255, 255, 255]);
    assert!(dir.join("JPEG/b.jpg").exists());
    // The pictures the job started from are as they were.
    assert_eq!(pixel(&dir.join("a.png")), [255, 0, 0, 255]);
    assert!(report.to_text().contains("FAILED"));
}

#[test]
fn files_already_there_are_numbered_replaced_or_skipped() {
    let dir = folder("clash");
    picture(&dir.join("a.png"), 10, 10, [10, 20, 30]);
    let mut same = Output::new(Target::Image(ExportFormat::Png));
    same.suffix = String::new();
    let mut job = Job {
        outputs: vec![same],
        ..Job::default()
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let files = vec![dir.join("a.png")];
    let run = |job: &Job| {
        run_batch(
            job,
            &files,
            &common::shared_fonts(),
            &cancel,
            &mut |_, _, _| {},
        )
    };
    // The output would be the input itself: it is written as "a 2.png".
    assert_eq!(run(&job).written(), 1);
    assert!(dir.join("a 2.png").exists());
    assert_eq!(run(&job).written(), 1);
    assert!(dir.join("a 3.png").exists());
    job.clash = Clash::Skip;
    let report = run(&job);
    assert_eq!(report.written(), 0);
    assert!(report.files[0].notes.iter().any(|n| n.contains("Skipped")));
    job.clash = Clash::Replace;
    job.outputs[0].suffix = "_x".into();
    assert_eq!(run(&job).written(), 1);
    assert_eq!(run(&job).written(), 1);
    assert!(dir.join("a_x.png").exists());
    assert!(!dir.join("a_x 2.png").exists());
    assert_eq!(
        pixel(&dir.join("a.png")),
        [10, 20, 30, 255],
        "never overwritten"
    );
}

#[test]
fn a_destination_folder_and_subfolders() {
    let dir = folder("dest");
    std::fs::create_dir_all(dir.join("in/deeper")).unwrap();
    picture(&dir.join("in/a.png"), 10, 10, [1, 2, 3]);
    picture(&dir.join("in/deeper/b.png"), 10, 10, [1, 2, 3]);
    assert_eq!(collect(&[dir.join("in")], false).len(), 1);
    let files = collect(&[dir.join("in")], true);
    assert_eq!(files.len(), 2);
    let job = Job {
        outputs: vec![Output::new(Target::Psd)],
        destination: Destination::Folder(dir.join("out")),
        ..Job::default()
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let report = run_batch(
        &job,
        &files,
        &common::shared_fonts(),
        &cancel,
        &mut |_, _, _| {},
    );
    assert_eq!(report.failed(), 0, "{}", report.to_text());
    assert!(dir.join("out/a.psd").exists() && dir.join("out/b.psd").exists());
}

#[test]
fn a_job_with_no_output_or_twin_outputs_is_refused() {
    assert!(Job::default().problem().is_some());
    let png = Output::new(Target::Image(ExportFormat::Png));
    let twins = Job {
        outputs: vec![png.clone(), png],
        ..Job::default()
    };
    assert!(twins.problem().is_some());
    assert!(job().problem().is_none());
}

#[test]
fn cancelling_stops_before_the_next_file() {
    let dir = folder("cancel");
    picture(&dir.join("a.png"), 10, 10, [0; 3]);
    picture(&dir.join("b.png"), 10, 10, [0; 3]);
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    let files = collect(std::slice::from_ref(&dir), false);
    let report = run_batch(
        &job(),
        &files,
        &common::shared_fonts(),
        &cancel,
        &mut |done, _, _| {
            if done == 0 {
                flag.store(true, Ordering::Relaxed);
            }
        },
    );
    assert!(report.stopped);
    assert_eq!(report.files.len(), 1);
}

#[test]
fn a_step_in_a_batch_can_be_a_script() {
    let dir = folder("scriptstep");
    picture(&dir.join("a.png"), 100, 50, [0; 3]);
    let mut job = job();
    job.steps = vec![Step::Script("fit(20, 20); log(variable(\"file\"));".into())];
    let cancel = Arc::new(AtomicBool::new(false));
    let report = run_batch(
        &job,
        &[dir.join("a.png")],
        &common::shared_fonts(),
        &cancel,
        &mut |_, _, _| {},
    );
    assert_eq!(report.failed(), 0, "{}", report.to_text());
    assert!(report.files[0].notes.contains(&"a".to_owned()));
    let out = io::open(&dir.join("PNG/a.png")).unwrap().doc;
    assert_eq!(out.width, 20);
}
