//! Running a job over many files, one at a time and with no window.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{Clash, Destination, FileReport, Fonts, Job, Output, Report, Run, Target};
use crate::io::{self, Options, export_with, extension, heic, raw, sizes};

/// Files that Photogon can open, by extension.
const OPENABLE: &[&str] = &[
    "png", "jpg", "jpeg", "tif", "tiff", "gif", "bmp", "tga", "webp", "exr", "hdr", "avif", "psd",
    "psb", "photogon", "lamina", "svg", "svgz", "pdf",
];

pub fn openable(path: &Path) -> bool {
    let ext = extension(path);
    OPENABLE.contains(&ext.as_str())
        || raw::is_raw(&ext)
        || (heic::ON_THIS_SYSTEM && heic::EXTENSIONS.contains(&ext.as_str()))
}

/// How many folders deep a search for files goes.
const DEPTH: usize = 12;

/// The files to work on: the given files, and the files inside the given
/// folders (and their folders, if `subfolders`), by name. Links are not
/// followed, so a folder that points at itself ends.
pub fn collect(inputs: &[PathBuf], subfolders: bool) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for path in inputs {
        if path.is_dir() {
            walk(path, subfolders, DEPTH, &mut found);
        } else if openable(path) {
            found.push(path.clone());
        }
    }
    found
}

fn walk(folder: &Path, subfolders: bool, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(folder) else {
        return;
    };
    let mut entries: Vec<_> = read.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() && subfolders && depth > 0 {
            walk(&path, subfolders, depth - 1, found);
        } else if kind.is_file() && openable(&path) {
            found.push(path);
        }
    }
}

/// The first free name: `name.ext`, then `name 2.ext`, `name 3.ext`.
fn numbered(path: &Path, input: &Path) -> PathBuf {
    let taken = |p: &Path| p.exists() || p == input;
    if !taken(path) {
        return path.to_owned();
    }
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    (2..)
        .map(|n| path.with_file_name(format!("{stem} {n}.{ext}")))
        .find(|p| !taken(p))
        .unwrap_or_else(|| path.to_owned())
}

/// Where `output` goes for `input`, or `None` if the file should be skipped.
fn path_for(job: &Job, output: &Output, input: &Path) -> Result<Option<PathBuf>, String> {
    let base = match &job.destination {
        Destination::Folder(f) => f.clone(),
        Destination::Beside => input.parent().map(Path::to_path_buf).unwrap_or_default(),
    };
    let dir = match sizes::plain(&output.folder).trim() {
        "" => base,
        name => base.join(name),
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let name = format!(
        "{stem}{}.{}",
        sizes::plain(&output.suffix),
        output.target.extension()
    );
    let path = dir.join(name);
    let same_file = path == input;
    Ok(match job.clash {
        Clash::Number => Some(numbered(&path, input)),
        Clash::Replace if !same_file => Some(path),
        Clash::Replace => Some(numbered(&path, input)),
        Clash::Skip if path.exists() || same_file => None,
        Clash::Skip => Some(path),
    })
}

fn write(doc: &crate::Document, path: &Path, output: &Output) -> Result<Vec<String>, String> {
    let wrapped = |e: io::IoError| format!("{}: {e}", path.display());
    match output.target {
        Target::Image(format) => {
            let options = Options {
                metadata: output.metadata.into(),
                resize: output.resize,
                ..Options::default()
            };
            export_with(doc, path, format, options).map_err(wrapped)
        }
        Target::Psd | Target::Project => {
            let mut notes = io::save(doc, path).map_err(wrapped)?;
            if !output.resize.is_none(doc.width, doc.height) {
                notes.push("A layered file is written at the picture's own size.".to_owned());
            }
            Ok(notes)
        }
    }
}

/// Opens one file, runs the steps on it and writes every output.
pub fn run_file(job: &Job, input: &Path, with: &Run) -> FileReport {
    let mut report = FileReport {
        input: input.to_owned(),
        ..FileReport::default()
    };
    if let Err(e) = process(job, input, with, &mut report) {
        report.error = Some(e);
    }
    report.notes.dedup();
    report
}

fn process(job: &Job, input: &Path, with: &Run, report: &mut FileReport) -> Result<(), String> {
    let loaded = io::open(input).map_err(|e| format!("cannot open it: {e}"))?;
    report.notes.extend(loaded.warnings);
    let mut doc = loaded.doc;
    let mut vars: BTreeMap<String, String> = with.vars.clone();
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    vars.insert("file".to_owned(), stem.to_owned());
    let here = Run {
        vars: &vars,
        ..with.clone()
    };
    for step in &job.steps {
        let notes = step
            .run(&mut doc, &here)
            .map_err(|e| format!("{}: {e}", step.label()))?;
        report.notes.extend(notes);
    }
    doc.match_depth();
    for output in &job.outputs {
        match path_for(job, output, input)? {
            Some(path) => {
                report.notes.extend(write(&doc, &path, output)?);
                report.written.push(path);
            }
            None => report.notes.push(format!(
                "Skipped a {} file that already exists.",
                output.target.extension()
            )),
        }
    }
    Ok(())
}

/// Runs the job on every file, telling `progress` (done, total, the file
/// about to be opened) as it goes. A file that fails does not stop the rest.
pub fn run_batch(
    job: &Job,
    files: &[PathBuf],
    fonts: &Fonts,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(usize, usize, &Path),
) -> Report {
    let mut report = Report::default();
    if let Some(problem) = job.problem() {
        report.files.push(FileReport {
            error: Some(problem),
            ..FileReport::default()
        });
        return report;
    }
    let vars = BTreeMap::new();
    let with = Run {
        fonts,
        vars: &vars,
        cancel: Some(Arc::clone(cancel)),
    };
    for (i, file) in files.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            report.stopped = true;
            break;
        }
        progress(i, files.len(), file);
        report.files.push(run_file(job, file, &with));
    }
    progress(report.files.len(), files.len(), Path::new(""));
    report
}
