//! Which layers show their effects as a list under them.

use std::collections::HashSet;

use photogon_core::{Document, LayerId};

fn filtered(l: &photogon_core::Layer) -> bool {
    matches!(&l.props.kind, photogon_core::LayerKind::Smart(s) if !s.filters.is_empty())
}

#[derive(Default)]
pub struct FxList {
    open: HashSet<LayerId>,
    /// The layers that had a style the last time; none until the first look.
    styled: Option<HashSet<LayerId>>,
}

impl FxList {
    pub fn is_open(&self, id: LayerId) -> bool {
        self.open.contains(&id)
    }

    pub fn toggle(&mut self, id: LayerId) {
        if !self.open.remove(&id) {
            self.open.insert(id);
        }
    }

    /// Opens the list of a layer that has just been given a style, when
    /// `expand` (Panel Options) asks for it. Those in a file that was opened
    /// start closed.
    pub fn notice(&mut self, doc: &Document, expand: bool) {
        let now: HashSet<LayerId> = doc
            .layers()
            .filter(|l| !l.props.effects.is_empty() || filtered(l))
            .map(|l| l.id)
            .collect();
        if let Some(before) = &self.styled
            && expand
        {
            self.open.extend(now.difference(before));
        }
        self.open.retain(|id| now.contains(id));
        self.styled = Some(now);
    }
}
