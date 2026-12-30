//! The JSON side of the project format.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::planes::PlaneInfo;
use crate::depth::Depth;
use crate::doc::{ChannelKind, Document, LayerId, LayerKind, LayerProps, PenPath};
use crate::mode::ModeSpec;

/// 1: Photogon 0.1. 2: Photogon 0.2 (layer locks, links and colour labels).
/// 3: bit depth (8, 16 or 32 bits per channel), print resolution, photo
/// metadata, colour profile and colour mode. Every field added since
/// version 1 has a serde default, so older files open unchanged; a file newer
/// than this is refused rather than half read.
/// 4: layer comps, defined patterns, the shared light, advanced blending and
/// the Phase 4 layer styles, fill layers, smart objects (their originals are
/// stored apart from the layers) and artboards.
/// 5: slices, colour samplers, the ruler, notes and counts.
/// 6: rich text (style runs, paragraph boxes and settings, warp, text on a
/// path), shape fills, strokes and combined shapes, character and paragraph
/// styles, and the shape library.
/// 7: guides.
/// 8: variables and data sets, and the animation timeline.
/// 10: Camera Raw and Liquify as smart filters, and the planes of Vanishing
/// Point.
/// 11: CMYK, Lab and Multichannel pictures that store their own values, 32
/// bits in linear light, and Camera Raw masks found by a model. Only files
/// that have any of these say so; the others still open in Photogon 0.3.3.
pub const VERSION: u32 = 11;

/// What everything else is saved as.
pub const PLAIN: u32 = 10;

fn is_false(v: &bool) -> bool {
    !v
}

#[derive(Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub depth: Depth,
    #[serde(default = "super::info::default_dpi")]
    pub dpi: f32,
    /// Colour mode; files from before it was added are RGB.
    #[serde(default = "super::info::default_mode")]
    pub mode: ModeSpec,
    pub root: Vec<LayerId>,
    pub active: Option<LayerId>,
    pub layers: Vec<LayerEntry>,
    #[serde(default)]
    pub paths: Vec<PenPath>,
    #[serde(default)]
    pub selection: Option<PlaneInfo>,
    /// Alpha and spot channels.
    #[serde(default)]
    pub channels: Vec<ChannelEntry>,
    /// Shared light, patterns and layer comps (version 4).
    #[serde(default)]
    pub extras: super::extras::ExtrasEntry,
    /// The values are linear light (version 11).
    #[serde(default, skip_serializing_if = "is_false")]
    pub linear: bool,
    /// Colors picked as inks or Lab, by the RGB that stands for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub typed: Vec<([u8; 3], [u16; 4])>,
}

#[derive(Serialize, Deserialize)]
pub struct ChannelEntry {
    pub id: u64,
    pub name: String,
    pub visible: bool,
    pub kind: ChannelSpec,
    pub plane: PlaneInfo,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChannelSpec {
    Alpha,
    Spot { color: [u8; 4], solidity: u8 },
}

impl From<ChannelKind> for ChannelSpec {
    fn from(kind: ChannelKind) -> Self {
        match kind {
            ChannelKind::Alpha => Self::Alpha,
            ChannelKind::Spot { color, solidity } => Self::Spot { color, solidity },
        }
    }
}

impl From<ChannelSpec> for ChannelKind {
    fn from(spec: ChannelSpec) -> Self {
        match spec {
            ChannelSpec::Alpha => Self::Alpha,
            ChannelSpec::Spot { color, solidity } => Self::Spot {
                color,
                solidity: solidity.min(100),
            },
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct LayerEntry {
    pub id: LayerId,
    pub props: LayerProps,
    pub pixels: PlaneInfo,
    #[serde(default)]
    pub mask: Option<PlaneInfo>,
    /// The mask of a smart object's filters.
    #[serde(default)]
    pub filter_mask: Option<PlaneInfo>,
}

/// Removes dangling or repeated references from a damaged file so the layer
/// tree is always sound. Orphaned layers are kept at the top level.
pub fn repair(doc: &mut Document) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut broken = false;
    let known: BTreeSet<LayerId> = doc.layers.keys().copied().collect();
    let mut clean = |list: &mut Vec<LayerId>| {
        let before = list.len();
        list.retain(|id| known.contains(id) && seen.insert(*id));
        broken |= list.len() != before;
    };
    clean(&mut doc.root);
    for layer in doc.layers.values_mut() {
        if let LayerKind::Group { children, .. } = &mut layer.props.kind {
            clean(children);
        }
    }
    let orphans: Vec<LayerId> = known.difference(&seen).copied().collect();
    broken |= !orphans.is_empty();
    doc.root.extend(orphans);
    if doc.active.is_none_or(|a| !known.contains(&a)) {
        doc.active = doc.root.last().copied();
    }
    if broken {
        vec!["The layer tree in this file was damaged and has been repaired.".into()]
    } else {
        Vec::new()
    }
}
