//! Helpers for the automation tests.

use std::path::PathBuf;

use photogon_core::Document;
use photogon_core::adjust::Adjustment;
use photogon_core::automate::{Job, Output, Step, Target};
use photogon_core::io::{self, ExportFormat, Resize};

pub fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-auto-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn picture(path: &std::path::Path, w: u32, h: u32, rgb: [u8; 3]) {
    let doc = Document::new(w, h, Some([rgb[0], rgb[1], rgb[2], 255]));
    io::export(&doc, path, ExportFormat::Png).unwrap();
}

pub fn pixel(path: &std::path::Path) -> [u8; 4] {
    io::open(path)
        .unwrap()
        .doc
        .active_layer()
        .unwrap()
        .pixel8(0, 0)
}

pub fn job() -> Job {
    let mut small = Output::new(Target::Image(ExportFormat::Png));
    small.resize = Resize::Width(20);
    small.folder = "PNG".into();
    let mut jpeg = Output::new(Target::Image(ExportFormat::Jpeg(80)));
    jpeg.folder = "JPEG".into();
    Job {
        steps: vec![Step::Adjust(Adjustment::Invert)],
        outputs: vec![small, jpeg],
        ..Job::default()
    }
}
