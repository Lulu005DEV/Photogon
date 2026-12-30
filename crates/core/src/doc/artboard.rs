//! Artboards: groups that are pages of their own on a shared canvas.

use serde::{Deserialize, Serialize};

use super::{Document, Layer, LayerId, LayerKind};
use crate::blend::BlendMode;
use crate::color::{Rgba8, WHITE};
use crate::geom::IRect;
use crate::transform::crop;

/// Where an artboard is and what sits behind its contents.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Artboard {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    /// None leaves the artboard transparent.
    pub background: Option<Rgba8>,
}

impl Artboard {
    pub fn rect(&self) -> IRect {
        IRect::new(self.x, self.y, self.w as i32, self.h as i32)
    }
}

impl Document {
    /// The top-level artboards, bottom first.
    pub fn artboards(&self) -> Vec<LayerId> {
        let is = |id: &&LayerId| self.layer(**id).is_some_and(|l| l.props.artboard.is_some());
        self.root().iter().filter(is).copied().collect()
    }

    pub(super) fn make_artboard(&mut self, name: &str, board: Artboard) -> Layer {
        let kind = LayerKind::Group {
            children: Vec::new(),
            expanded: true,
        };
        let mut layer = Layer::new(self.allocate_id(), name, kind);
        layer.props.blend = BlendMode::Normal;
        layer.props.artboard = Some(board);
        layer
    }

    /// Makes the whole canvas an artboard holding `ids`.
    pub fn artboard_from_layers(&mut self, ids: &[LayerId]) -> Option<LayerId> {
        let first = *ids.first()?;
        self.free_background();
        let group = self.group_layer(first)?;
        // `ids` run bottom first; keep that order inside the artboard.
        for (n, &other) in ids[1..].iter().enumerate() {
            self.move_layer(other, Some(group), n + 1);
        }
        let board = Artboard {
            x: 0,
            y: 0,
            w: self.width,
            h: self.height,
            background: Some(WHITE),
        };
        self.open(Some(group));
        let layer = self.layer_mut(group)?;
        layer.props.artboard = Some(board);
        layer.props.blend = BlendMode::Normal;
        let name = self.unique_name("Artboard");
        self.layer_mut(group)?.props.name = name;
        Some(group)
    }

    /// A document holding just one artboard's picture, for export.
    pub fn artboard_document(&self, id: LayerId) -> Option<Document> {
        let board = self.layer(id)?.props.artboard?;
        let mut copy = self.isolate(&[id]);
        copy.info = self.info.clone();
        copy.depth = self.depth;
        copy.extras = self.extras.clone();
        // Cut to the artboard and put its corner at the origin.
        let wide = board.rect().union(copy.canvas());
        let _ = crop(
            &mut copy,
            IRect::new(0, 0, wide.right(), wide.bottom()),
            false,
        );
        if !crop(&mut copy, board.rect(), true) && board.rect() != copy.canvas() {
            return None;
        }
        if let Some(layer) = copy.layer_mut(id)
            && let Some(a) = &mut layer.props.artboard
        {
            (a.x, a.y) = (0, 0);
        }
        Some(copy)
    }
}
