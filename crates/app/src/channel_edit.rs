//! An alpha or spot channel that is open by itself. The tab then holds a gray
//! picture of the channel instead of its own document, so that every tool,
//! adjustment and filter works on it. Going back to the picture puts what
//! came of it into the channel, as one step.

use photogon_core::doc::ChannelId;
use photogon_core::history::History;
use photogon_core::mode::ModeRequest;
use photogon_core::{Document, LayerId, Plane, composite};

use crate::session::{Snapshot, Solo, Tab};

/// What the tab goes back to.
pub struct ChannelEdit {
    pub id: ChannelId,
    pub name: String,
    main: Document,
    opened: Document,
    history: History,
    snapshots: Vec<Snapshot>,
    solo: Option<Solo>,
    chosen: Vec<LayerId>,
    masks: [Option<LayerId>; 3],
}

/// A gray picture of a channel's values.
pub fn picture_of(plane: &Plane<u8>, like: &Document) -> Document {
    let mut doc = Document::new(like.width, like.height, Some([0, 0, 0, 255]));
    let _ = doc.convert_mode(&ModeRequest::Gray);
    // Its numbers are shown as they are.
    (doc.info.icc, doc.info.dpi) = (None, like.info.dpi);
    let canvas = doc.canvas();
    for tile in photogon_core::tile::tiles_in(canvas) {
        let rect = tile.rect().intersect(canvas);
        let values = plane.read_rect(rect).into_iter();
        let px: Vec<_> = values.map(|v| [v, v, v, 255]).collect();
        if let Some(layer) = doc.active_layer_mut() {
            layer.write_canvas8(rect, &px);
        }
    }
    doc
}

/// The values of that picture again. Clear places are black.
fn values_of(doc: &Document) -> Plane<u8> {
    let mut plane = Plane::new(0);
    let coords: Vec<_> = photogon_core::tile::tiles_in(doc.canvas()).collect();
    for tile in composite::render_tiles(doc, &coords) {
        let value = |p: &[u8; 4]| (u32::from(p[0]) * u32::from(p[3]) + 127) / 255;
        let values: Vec<u8> = tile.pixels.iter().map(|p| value(p) as u8).collect();
        plane.write_rect(tile.rect, &values);
    }
    plane
}

impl Tab {
    /// The picture, also while one of its channels is open.
    pub fn main_doc(&self) -> &Document {
        self.channel_edit.as_ref().map_or(&self.doc, |e| &e.main)
    }

    /// The picture with what has been done to the open channel.
    pub fn whole(&self) -> Document {
        let Some(edit) = &self.channel_edit else {
            return self.doc.clone();
        };
        let mut doc = edit.main.clone();
        if self.history.applied() > 0
            && let Some(channel) = doc.channel_mut(edit.id)
        {
            channel.plane = values_of(&self.doc);
        }
        doc
    }

    pub(crate) fn changed_in_channel(&self, saved: u64) -> bool {
        self.channel_edit
            .as_ref()
            .is_some_and(|e| e.history.state() != saved || self.history.applied() > 0)
    }

    /// Shows a channel alone, ready to be worked on.
    pub fn open_channel(&mut self, id: ChannelId) {
        if self.channel_edit.as_ref().is_some_and(|e| e.id == id) {
            return;
        }
        self.close_channel();
        self.finish_gesture();
        let Some(channel) = self.doc.channel(id) else {
            return;
        };
        let name = channel.name.clone();
        let mut picture = picture_of(&channel.plane, &self.doc);
        picture.selection.clone_from(&self.doc.selection);
        self.channel = Some(id);
        self.proof.plate = None;
        let limit = self.history.limit();
        let main = std::mem::replace(&mut self.doc, picture);
        self.channel_edit = Some(Box::new(ChannelEdit {
            id,
            name,
            main,
            opened: std::mem::replace(&mut self.opened, self.doc.clone()),
            history: std::mem::replace(&mut self.history, History::with_limit(limit)),
            snapshots: std::mem::take(&mut self.snapshots),
            solo: self.solo.take(),
            chosen: std::mem::take(&mut self.chosen),
            masks: [
                self.mask_of.take(),
                self.vector_of.take(),
                self.filters_of.take(),
            ],
        }));
        self.cache.forget();
    }

    /// Back to the picture. Whether a channel was open.
    pub fn close_channel(&mut self) -> bool {
        self.finish_gesture();
        let Some(edit) = self.channel_edit.take() else {
            return false;
        };
        let changed = self.history.applied() > 0;
        let picture = std::mem::replace(&mut self.doc, edit.main);
        (self.opened, self.history) = (edit.opened, edit.history);
        (self.snapshots, self.solo) = (edit.snapshots, edit.solo);
        self.chosen = edit.chosen;
        [self.mask_of, self.vector_of, self.filters_of] = edit.masks;
        self.cache.forget();
        if changed {
            let plane = values_of(&picture);
            self.edit("Edit Channel", |doc| {
                if let Some(channel) = doc.channel_mut(edit.id) {
                    channel.plane = plane;
                }
                doc.selection = picture.selection;
            });
        }
        true
    }
}
