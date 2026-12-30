//! What a batch does to each file, and where the results go.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::Step;
use crate::io::{ExportFormat, Resize};

/// What one output file is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Target {
    /// A flat picture.
    Image(ExportFormat),
    /// A layered Photoshop file.
    Psd,
    /// A Photogon project.
    Project,
}

impl Target {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Image(f) => f.extension(),
            Self::Psd => "psd",
            Self::Project => crate::io::PROJECT_EXTENSION,
        }
    }
}

fn yes() -> bool {
    true
}

/// One file written for each file the job opens. The Image Processor has
/// several of these, each in a folder of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Output {
    pub target: Target,
    /// Only for flat pictures; layered files keep the size they have.
    #[serde(default)]
    pub resize: Resize,
    /// A folder inside the destination, such as `JPEG`; empty means none.
    #[serde(default)]
    pub folder: String,
    /// Text added to the file name before the extension.
    #[serde(default)]
    pub suffix: String,
    #[serde(default = "yes")]
    pub metadata: bool,
}

impl Output {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            resize: Resize::Original,
            folder: String::new(),
            suffix: String::new(),
            metadata: true,
        }
    }
}

/// What to do when a file is already there. The picture the job started from
/// is never written over, whatever this says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Clash {
    /// Write `name 2.png`, `name 3.png` and so on.
    #[default]
    Number,
    Replace,
    Skip,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Destination {
    /// Next to each file the job opens.
    #[default]
    Beside,
    Folder(PathBuf),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub steps: Vec<Step>,
    pub outputs: Vec<Output>,
    #[serde(default)]
    pub destination: Destination,
    #[serde(default)]
    pub clash: Clash,
    /// Look inside the folders that were given.
    #[serde(default)]
    pub subfolders: bool,
}

impl Job {
    /// What is wrong with the job, if anything, in words for the person.
    pub fn problem(&self) -> Option<String> {
        if self.outputs.is_empty() {
            return Some("The job writes no files. Add an output.".to_owned());
        }
        for (i, o) in self.outputs.iter().enumerate() {
            let same =
                |p: &&Output| (p.target, &p.folder, &p.suffix) == (o.target, &o.folder, &o.suffix);
            if self.outputs[..i].iter().filter(same).count() > 0 {
                return Some(
                    "Two outputs would write the same file names. Give one a folder or a suffix."
                        .to_owned(),
                );
            }
        }
        None
    }
}

const KIND: &str = "photogon-job";

/// The file a droplet reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JobFile {
    pub kind: String,
    pub version: u32,
    pub job: Job,
}

impl JobFile {
    pub fn new(job: Job) -> Self {
        Self {
            kind: KIND.to_owned(),
            version: 1,
            job,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let file: Self = serde_json::from_str(text)
            .map_err(|e| format!("this is not a Photogon job file ({e})"))?;
        if file.kind != KIND {
            return Err("this is not a Photogon job file".to_owned());
        }
        if file.version > 1 {
            return Err("this job file was made by a newer Photogon".to_owned());
        }
        Ok(file)
    }
}
