//! A document taken apart for export: its artboards, its layer comps or its
//! layers, each as a document of its own.

use std::path::Path;

use super::export::export_with;
use super::slices::SliceExport;
use super::{IoError, Options};
use crate::automate::Target;
use crate::doc::{Document, LayerId, LayerKind};
use crate::transform::{TrimBasis, TrimSides, trim_image};

/// What one file is made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parts {
    Artboards,
    Comps,
    Layers {
        /// Leave out hidden layers, and layers in hidden groups.
        visible_only: bool,
    },
    /// These layers and groups, each as one file.
    Picked(Vec<LayerId>),
}

/// One of the parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Artboard(LayerId),
    Comp(u32),
    Layer(LayerId),
}

impl Document {
    /// The parts and their names, from the top of the panel down.
    pub fn parts(&self, what: Parts) -> Vec<(String, Part)> {
        let named = |id: LayerId| self.layer(id).map(|l| l.props.name.clone());
        match what {
            Parts::Artboards => self
                .artboards()
                .into_iter()
                .filter_map(|id| Some((named(id)?, Part::Artboard(id))))
                .collect(),
            Parts::Comps => (self.extras.comps.iter())
                .map(|c| (c.name.clone(), Part::Comp(c.id)))
                .collect(),
            Parts::Layers { visible_only } => self
                .all_rows()
                .into_iter()
                .map(|row| row.id)
                .filter(|&id| self.draws(id) && (!visible_only || self.in_view(id)))
                .filter_map(|id| Some((named(id)?, Part::Layer(id))))
                .collect(),
            Parts::Picked(ids) => ids
                .into_iter()
                .filter(|&id| self.subtree(id).iter().any(|&one| self.draws(one)))
                .filter_map(|id| Some((named(id)?, Part::Layer(id))))
                .collect(),
        }
    }

    /// Whether the layer has a picture of its own.
    fn draws(&self, id: LayerId) -> bool {
        self.layer(id).is_some_and(|l| match l.props.kind {
            LayerKind::Group { .. } | LayerKind::Adjustment(_) => false,
            LayerKind::Fill(_) => true,
            _ => !l.pixel_bounds().is_empty(),
        })
    }

    /// Whether the layer and every group around it are shown.
    fn in_view(&self, id: LayerId) -> bool {
        let mut at = Some(id);
        while let Some(layer) = at.and_then(|i| self.layer(i)) {
            if !layer.props.visible {
                return false;
            }
            at = self.parent_of(layer.id);
        }
        true
    }

    /// The part as a document. A layer keeps the groups it is in, with their
    /// masks and opacity, and is always shown, and a group shows what it
    /// shows; `trimmed` cuts off the empty edges around it.
    pub fn part(&self, part: Part, trimmed: bool) -> Option<Document> {
        match part {
            Part::Artboard(id) => self.artboard_document(id),
            Part::Comp(id) => {
                let mut copy = self.clone();
                copy.apply_comp(id).then_some(copy)
            }
            Part::Layer(id) => {
                let mut copy = self.clone();
                let mut kept = vec![id];
                while let Some(parent) = kept.last().and_then(|&at| self.parent_of(at)) {
                    kept.push(parent);
                }
                let within = self.subtree(id);
                let all = copy.layers().map(|l| l.id);
                let others: Vec<LayerId> = all.filter(|i| !within[1..].contains(i)).collect();
                for one in others {
                    if let Some(layer) = copy.layer_mut(one) {
                        layer.props.visible = kept.contains(&one);
                    }
                }
                // Its base is hidden now, so it stands on its own.
                copy.layer_mut(id)?.props.clipped = false;
                if trimmed {
                    trim_image(&mut copy, TrimBasis::Transparent, TrimSides::ALL);
                }
                Some(copy)
            }
        }
    }
}

/// `prefix_0000_name` for each part, safe on every system. The number keeps
/// two parts of the same name apart, and the files in order.
pub fn part_names(prefix: &str, names: &[String]) -> Vec<String> {
    let safe = |name: &str| -> String {
        let clean: String = name
            .chars()
            .map(|c| match c {
                c if c.is_alphanumeric() => c,
                ' ' | '-' | '_' => c,
                _ => '_',
            })
            .collect();
        clean.trim().chars().take(80).collect()
    };
    names
        .iter()
        .enumerate()
        .map(|(n, name)| match (safe(prefix), safe(name)) {
            (p, name) if p.is_empty() => format!("{n:04}_{name}"),
            (p, name) => format!("{p}_{n:04}_{name}"),
        })
        .collect()
}

/// How the files of `export_parts` are made.
#[derive(Clone, Debug)]
pub struct PartsJob {
    pub what: Parts,
    /// Cut the empty edges off layers.
    pub trimmed: bool,
    /// What every name starts with.
    pub prefix: String,
    pub target: Target,
    pub options: Options,
}

/// Writes one file for each part into `folder`. A file of the same name is
/// replaced.
pub fn export_parts(doc: &Document, folder: &Path, job: &PartsJob) -> Result<SliceExport, IoError> {
    let parts = doc.parts(job.what.clone());
    let names: Vec<String> = parts.iter().map(|p| p.0.clone()).collect();
    let names = part_names(&job.prefix, &names);
    let mut out = SliceExport::default();
    for ((title, part), name) in parts.into_iter().zip(names) {
        let Some(one) = doc.part(part, job.trimmed) else {
            out.notes.push(format!("{title} has nothing in it."));
            continue;
        };
        let path = folder.join(format!("{name}.{}", job.target.extension()));
        let notes = match job.target {
            Target::Image(format) => export_with(&one, &path, format, job.options)?,
            Target::Psd | Target::Project => super::save(&one, &path)?,
        };
        for note in notes {
            if !out.notes.contains(&note) {
                out.notes.push(note);
            }
        }
        out.files.push(path);
    }
    Ok(out)
}
