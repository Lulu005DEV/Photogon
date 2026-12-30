//! Turning the window's choices into a job.

use photogon_core::automate::{Action, Destination, Job, Output, Step, Target};
use photogon_core::io::Resize;

use super::{BatchDialog, Mode};
use crate::settings::ExportKind;

/// A kind of file a job can write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Image(ExportKind),
    /// A layered Photoshop file.
    Psd,
    /// A Photogon project.
    Project,
}

impl Kind {
    pub fn all() -> Vec<Self> {
        let mut all: Vec<Self> = ExportKind::ALL.iter().map(|k| Self::Image(*k)).collect();
        all.extend([Self::Psd, Self::Project]);
        all
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Image(k) => k.label(),
            Self::Psd => "Photoshop (layers kept)",
            Self::Project => "Photogon project",
        }
    }

    /// The folder the Image Processor puts this kind in.
    pub fn folder(self) -> &'static str {
        match self {
            Self::Image(ExportKind::Jpeg) => "JPEG",
            Self::Image(ExportKind::Png) => "PNG",
            Self::Image(ExportKind::Tiff) => "TIFF",
            Self::Image(ExportKind::Webp) => "WebP",
            Self::Image(_) => "Other",
            Self::Psd => "PSD",
            Self::Project => "Photogon",
        }
    }

    pub fn has_quality(self) -> bool {
        matches!(self, Self::Image(k) if k.has_quality(false))
    }
}

/// One kind of file, whether it is wanted, and how good.
#[derive(Clone, Copy, Debug)]
pub struct Out {
    pub kind: Kind,
    pub on: bool,
    pub quality: u8,
}

impl Out {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            on: true,
            quality: 90,
        }
    }

    pub fn target(self) -> Target {
        match self.kind {
            Kind::Image(k) => Target::Image(k.format(self.quality, false)),
            Kind::Psd => Target::Psd,
            Kind::Project => Target::Project,
        }
    }
}

/// What the Image Processor offers: JPEG on, the rest off.
pub fn processor_rows() -> Vec<Out> {
    [
        Kind::Image(ExportKind::Jpeg),
        Kind::Image(ExportKind::Png),
        Kind::Image(ExportKind::Tiff),
        Kind::Image(ExportKind::Webp),
        Kind::Psd,
    ]
    .into_iter()
    .map(|kind| Out {
        on: kind == Kind::Image(ExportKind::Jpeg),
        ..Out::new(kind)
    })
    .collect()
}

impl BatchDialog {
    /// The job the window describes, or what is wrong with it.
    pub fn job(&self, actions: &[Action]) -> Result<Job, String> {
        let mut steps = Vec::new();
        if self.fit {
            steps.push(Step::Fit {
                width: self.fit_width.max(1),
                height: self.fit_height.max(1),
                enlarge: false,
            });
        }
        if let Some(action) = self.action.and_then(|i| actions.get(i)) {
            steps.extend(action.steps.iter().cloned());
        }
        let outputs: Vec<Output> = match self.mode {
            Mode::Batch => vec![Output::new(self.single.target())],
            Mode::Processor => self
                .rows
                .iter()
                .filter(|r| r.on)
                .map(|r| Output {
                    folder: r.kind.folder().to_owned(),
                    resize: Resize::Original,
                    ..Output::new(r.target())
                })
                .collect(),
        };
        let destination = self
            .destination
            .clone()
            .map_or(Destination::Beside, Destination::Folder);
        let job = Job {
            steps,
            outputs,
            destination,
            clash: self.clash,
            subfolders: self.subfolders,
        };
        match job.problem() {
            Some(why) if self.mode == Mode::Processor && job.outputs.is_empty() => {
                Err(format!("{why} Tick at least one kind of file."))
            }
            Some(why) => Err(why),
            None => Ok(job),
        }
    }
}
