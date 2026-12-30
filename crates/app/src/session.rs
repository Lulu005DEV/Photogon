//! One open document and everything that belongs to its tab.

mod editing;

use std::path::PathBuf;

use photogon_core::cms::{ViewSettings, default_proof};
use photogon_core::doc::ChannelId;
use photogon_core::history::History;
use photogon_core::{Document, LayerId, Plane};

use crate::canvas::ants::Ants;
use crate::canvas::cache::Cache;
use crate::canvas::view::View;

/// A named copy of the document, kept until the tab closes.
pub struct Snapshot {
    pub name: String,
    pub(crate) doc: Document,
}

/// What an Alt+click on an eye left visible, for the next one to undo.
pub struct Solo {
    pub layer: LayerId,
    pub before: Vec<(LayerId, bool)>,
    pub after: Vec<(LayerId, bool)>,
}

pub struct Tab {
    pub id: u64,
    pub doc: Document,
    pub history: History,
    pub view: View,
    pub cache: Cache,
    pub ants: Ants,
    pub name: String,
    /// The file Save writes to.
    pub path: Option<PathBuf>,
    /// The file this was opened from or last saved to, for Revert, and how it
    /// was opened.
    pub source: Option<(PathBuf, photogon_core::io::ImportOptions)>,
    /// Its place among the files that were opened, counted as they were
    /// chosen.
    pub asked: Option<u64>,
    /// The tab and the smart object's original this is the inside of.
    pub inside: Option<(u64, u32)>,
    /// The settings its flat file is written with, once they were chosen.
    pub save_as: Option<photogon_core::io::SaveTarget>,
    saved_state: u64,
    /// The layer whose mask was last chosen for editing.
    pub mask_of: Option<LayerId>,
    /// The layer whose vector mask the path tools were last put on.
    pub vector_of: Option<LayerId>,
    /// The smart object whose filters' mask is edited in place of its own.
    pub filters_of: Option<LayerId>,
    /// The part of a frame that was picked last.
    pub part_of: Option<(LayerId, photogon_core::doc::FramePart)>,
    /// Which layers list their effects in the panel.
    pub fx: crate::panels::layers::FxList,
    pub solo: Option<Solo>,
    /// Layers picked in the panel with Ctrl or Shift, the active one included.
    /// Only counts while the active layer is in it (see `targets`).
    pub chosen: Vec<LayerId>,
    /// The selection that was last removed, for Reselect.
    pub last_selection: Option<Plane<u8>>,
    /// The history state last written to the recovery folder.
    pub autosaved: Option<u64>,
    pub snapshots: Vec<Snapshot>,
    /// The document as it was opened, for the History Brush.
    pub opened: Document,
    /// Shown in a window of its own instead of in the main window.
    pub detached: bool,
    /// What the History Brush paints from.
    pub history_source: crate::history_source::HistorySource,
    /// Soft proof and gamut warning for this window. Not saved.
    pub proof: ViewSettings,
    /// The channel chosen in the Channels panel.
    pub channel: Option<ChannelId>,
    /// The channel that is open by itself; `doc` is a picture of it then.
    pub channel_edit: Option<Box<crate::channel_edit::ChannelEdit>>,
    pub(crate) snapshot_count: u32,
    /// Snapshot taken when a drag or slider gesture began.
    gesture: Option<(String, Document)>,
    /// Selected pixels left floating by the Move tool.
    pub floats: crate::tools::floating::Floats,
    /// The last Free Transform, for Transform Again, and whether it moved
    /// only the selection's outline.
    pub last_transform: Option<(photogon_core::transform::Deform, bool)>,
}

impl Tab {
    pub fn new(id: u64, doc: Document, name: String, path: Option<PathBuf>) -> Self {
        Self {
            id,
            view: View::new(doc.width, doc.height),
            opened: doc.clone(),
            detached: false,
            doc,
            history: History::default(),
            cache: Cache::default(),
            ants: Ants::default(),
            name,
            source: path.clone().map(|p| (p, Default::default())),
            path,
            asked: None,
            inside: None,
            save_as: None,
            saved_state: 0,
            mask_of: None,
            vector_of: None,
            filters_of: None,
            part_of: None,
            fx: Default::default(),
            solo: None,
            chosen: Vec::new(),
            last_selection: None,
            autosaved: None,
            snapshots: Vec::new(),
            history_source: Default::default(),
            proof: ViewSettings::new(default_proof()),
            channel: None,
            channel_edit: None,
            snapshot_count: 0,
            gesture: None,
            floats: Default::default(),
            last_transform: None,
        }
    }

    /// The layer whose vector mask the path tools are editing, if any.
    pub fn vector_target(&self) -> Option<LayerId> {
        let layer = self.doc.active_layer()?;
        layer.props.vector_mask.as_ref()?;
        (self.vector_of == Some(layer.id)).then_some(layer.id)
    }

    /// A mask shown on its own goes away with its layer or when another layer
    /// is picked.
    pub fn leave_mask_view(&mut self) {
        self.follow_filter_mask();
        let masked = |id| {
            let layer = self.doc.layer(id);
            layer.is_some_and(|l| l.edited_mask().is_some())
        };
        if let Some(id) = self.proof.aids.mask_alone
            && (self.doc.active != Some(id) || !masked(id))
        {
            self.proof.aids.mask_alone = None;
        }
    }

    /// What the layer commands act on: every picked layer, bottom first, or
    /// just the active one.
    pub fn targets(&self) -> Vec<LayerId> {
        let Some(active) = self.doc.active else {
            return Vec::new();
        };
        let mut ids = if self.chosen.contains(&active) {
            self.chosen.clone()
        } else {
            vec![active]
        };
        ids.retain(|&id| self.doc.layer(id).is_some());
        self.doc.stacked(&ids)
    }

    /// Like `targets`, plus the layers linked to them.
    pub fn linked_targets(&self) -> Vec<LayerId> {
        self.doc.stacked(&self.doc.with_links(&self.targets()))
    }

    /// Remembers a selection that a change has just removed.
    fn note_selection(&mut self, before: &Document) {
        if self.doc.selection.is_none()
            && let Some(old) = &before.selection
        {
            self.last_selection = Some(old.clone());
        }
    }

    pub fn modified(&self) -> bool {
        if self.channel_edit.is_some() {
            return self.changed_in_channel(self.saved_state);
        }
        self.history.state() != self.saved_state
    }

    pub fn mark_saved(&mut self, state: u64) {
        self.saved_state = state;
    }

    /// Counts the document as changed, as for work that was recovered.
    pub fn mark_unsaved(&mut self) {
        self.saved_state = u64::MAX;
    }

    /// Applies a change as a single undo step.
    /// The channel selected in the panel, if it still exists.
    pub fn chosen_channel(&self) -> Option<ChannelId> {
        self.channel
            .filter(|id| self.main_doc().channel(*id).is_some())
    }
}
