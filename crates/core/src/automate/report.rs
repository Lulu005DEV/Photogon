//! What a batch did.

use std::path::PathBuf;

/// What happened to one file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileReport {
    pub input: PathBuf,
    pub written: Vec<PathBuf>,
    /// Things worth knowing: what a format could not keep, outputs skipped.
    pub notes: Vec<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub files: Vec<FileReport>,
    /// The person stopped the job before it reached every file.
    pub stopped: bool,
}

impl Report {
    pub fn failed(&self) -> usize {
        self.files.iter().filter(|f| f.error.is_some()).count()
    }

    pub fn written(&self) -> usize {
        self.files.iter().map(|f| f.written.len()).sum()
    }

    pub fn summary(&self) -> String {
        let (n, bad) = (self.files.len(), self.failed());
        let mut text = format!("{n} file(s) processed, {} written", self.written());
        if bad > 0 {
            text.push_str(&format!(", {bad} failed"));
        }
        if self.stopped {
            text.push_str(". Stopped before the end");
        }
        text.push('.');
        text
    }

    /// The whole report as text, for a log file or the report window.
    pub fn to_text(&self) -> String {
        let mut out = self.summary();
        for f in &self.files {
            out.push_str(&format!("\n\n{}", f.input.display()));
            match &f.error {
                Some(e) => out.push_str(&format!("\n  FAILED: {e}")),
                None => f
                    .written
                    .iter()
                    .for_each(|p| out.push_str(&format!("\n  wrote {}", p.display()))),
            }
            f.notes
                .iter()
                .for_each(|n| out.push_str(&format!("\n  note: {n}")));
        }
        out.push('\n');
        out
    }
}
