//! Which part of a frame is picked: its outline, the picture in it, or both.

use photogon_core::doc::FramePart;
use photogon_core::{IRect, LayerId};

use crate::session::Tab;

impl Tab {
    /// The part of frame `id` that Move and Free Transform change.
    pub fn frame_part(&self, id: LayerId) -> FramePart {
        match self.part_of {
            Some((of, part)) if of == id => part,
            _ => FramePart::Both,
        }
    }

    pub fn pick_part(&mut self, id: LayerId, part: FramePart) {
        self.part_of = Some((id, part));
    }

    /// The part to transform when `ids` is a single frame.
    pub fn part_to_change(&self, ids: &[LayerId]) -> Option<(LayerId, FramePart)> {
        let [id] = ids else {
            return None;
        };
        self.doc.layer(*id)?.frame()?;
        Some((*id, self.frame_part(*id)))
    }

    /// Moves or resizes an artboard as one step.
    pub fn set_artboard(&mut self, id: LayerId, to: IRect) {
        self.finish_gesture();
        self.begin_gesture("Artboard");
        self.doc.set_artboard_rect(id, to);
        self.fit_artboards();
        self.finish_gesture();
    }
}
