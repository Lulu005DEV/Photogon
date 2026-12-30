//! Which layers a tool looks at when it samples, copies or heals.

use serde::{Deserialize, Serialize};

use crate::composite::render_look;
use crate::depth::Px;
use crate::doc::{Document, LayerId, LayerKind};
use crate::geom::IRect;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SampleFrom {
    #[default]
    Current,
    Below,
    All,
}

impl SampleFrom {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Current, "Current Layer"),
        (Self::Below, "Current & Below"),
        (Self::All, "All Layers"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scope {
    pub from: SampleFrom,
    /// Leave out what adjustment layers do. It makes no difference to
    /// Current Layer, which never includes them.
    pub no_adjustments: bool,
}

impl Scope {
    pub const LAYER: Self = Self {
        from: SampleFrom::Current,
        no_adjustments: false,
    };
    pub const PICTURE: Self = Self {
        from: SampleFrom::All,
        no_adjustments: false,
    };

    /// The picture this scope sees, or `None` when that is one layer's own
    /// pixels. The copy shares its pixels with `doc`.
    pub fn picture(self, doc: &Document, layer: LayerId) -> Option<Document> {
        if self.from == SampleFrom::Current {
            return None;
        }
        let mut view = doc.clone();
        let mut hidden = Vec::new();
        if self.from == SampleFrom::Below {
            hidden = above(doc, layer);
        }
        if self.no_adjustments {
            let adjusting =
                |l: &&crate::doc::Layer| matches!(l.props.kind, LayerKind::Adjustment(_));
            hidden.extend(doc.layers().filter(adjusting).map(|l| l.id));
        }
        for id in hidden {
            if let Some(l) = view.layer_mut(id) {
                l.props.visible = false;
            }
        }
        Some(view)
    }

    /// How `rect` looks as this scope sees it, in sRGB or the document's own
    /// RGB.
    pub fn look(self, doc: &Document, layer: LayerId, rect: IRect) -> Option<Vec<Px>> {
        // The usual choices need no copy of the document.
        if self == Self::PICTURE {
            return Some(render_look(doc, rect));
        }
        match self.picture(doc, layer) {
            Some(view) => Some(render_look(&view, rect)),
            None => doc.layer(layer).map(|l| doc.layer_shown(l, rect)),
        }
    }
}

/// Everything stacked over `layer`: what comes after it in its group, and
/// after each group it is in.
fn above(doc: &Document, layer: LayerId) -> Vec<LayerId> {
    let mut out = Vec::new();
    let mut at = Some(layer);
    while let Some(id) = at {
        let parent = doc.parent_of(id);
        let row = doc.siblings(parent);
        let after = row.iter().skip_while(|&&s| s != id).skip(1);
        out.extend(after.copied());
        at = parent;
    }
    out
}
