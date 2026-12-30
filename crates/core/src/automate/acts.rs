//! The steps of an action that have nothing to set.

use serde::{Deserialize, Serialize};

use crate::doc::{Document, LayerId, MaskStart, add_mask, apply_mask, invert_mask, remove_mask};
use crate::select::{self, pixels};

/// Changes with nothing to set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Act {
    SelectAll,
    Deselect,
    Inverse,
    Delete,
    Duplicate,
    ViaCopy,
    ViaCut,
    MergeDown,
    MergeVisible,
    StampVisible,
    NewGroup,
    Group,
    Ungroup,
    Rasterize,
    ToSmart,
    FromBackground,
    AddMask,
    DeleteMask,
    ApplyMask,
    InvertMask,
    Clear,
}

impl Act {
    pub fn label(self) -> &'static str {
        match self {
            Self::SelectAll => "Select All",
            Self::Deselect => "Deselect",
            Self::Inverse => "Select Inverse",
            Self::Delete => "Delete Layer",
            Self::Duplicate => "Duplicate Layer",
            Self::ViaCopy => "Layer Via Copy",
            Self::ViaCut => "Layer Via Cut",
            Self::MergeDown => "Merge Down",
            Self::MergeVisible => "Merge Visible",
            Self::StampVisible => "Stamp Visible",
            Self::NewGroup => "New Group",
            Self::Group => "Group Layers",
            Self::Ungroup => "Ungroup Layers",
            Self::Rasterize => "Rasterize Layer",
            Self::ToSmart => "Convert to Smart Object",
            Self::FromBackground => "Layer from Background",
            Self::AddMask => "Add Layer Mask",
            Self::DeleteMask => "Delete Layer Mask",
            Self::ApplyMask => "Apply Layer Mask",
            Self::InvertMask => "Invert Mask",
            Self::Clear => "Clear",
        }
    }

    /// The one that a step of the history stands for, by its name.
    pub fn named(label: &str) -> Option<Self> {
        Some(match label {
            "Select All" => Self::SelectAll,
            "Deselect" => Self::Deselect,
            "Select Inverse" => Self::Inverse,
            "Delete Layer" => Self::Delete,
            "Duplicate Layer" => Self::Duplicate,
            "Layer Via Copy" => Self::ViaCopy,
            "Layer Via Cut" => Self::ViaCut,
            "Merge Down" => Self::MergeDown,
            "Merge Visible" => Self::MergeVisible,
            "Stamp Visible" => Self::StampVisible,
            "New Group" => Self::NewGroup,
            "Group Layers" => Self::Group,
            "Ungroup Layers" => Self::Ungroup,
            "Rasterize Layer" => Self::Rasterize,
            "Convert to Smart Object" => Self::ToSmart,
            "Layer from Background" => Self::FromBackground,
            "Add Layer Mask" => Self::AddMask,
            "Delete Layer Mask" => Self::DeleteMask,
            "Apply Layer Mask" => Self::ApplyMask,
            "Invert Mask" => Self::InvertMask,
            "Clear" | "Cut Pixels" => Self::Clear,
            _ => return None,
        })
    }

    pub(super) fn run(self, doc: &mut Document) -> bool {
        match self {
            Self::SelectAll => select::select_all(doc),
            Self::Deselect => select::deselect(doc),
            Self::Inverse => select::invert(doc),
            Self::MergeVisible => return doc.merge_visible().is_some(),
            Self::StampVisible => return doc.stamp_visible().is_some(),
            Self::NewGroup => {
                doc.new_group();
            }
            _ => {
                let Some(id) = doc.active else {
                    return false;
                };
                return self.run_on(doc, id);
            }
        }
        true
    }

    fn run_on(self, doc: &mut Document, id: LayerId) -> bool {
        let made = match self {
            Self::Delete => return doc.remove(id),
            Self::Duplicate => doc.duplicate(id),
            Self::ViaCopy => doc
                .layer_via_selection(id, false)
                .or_else(|| doc.duplicate(id)),
            Self::ViaCut => doc.layer_via_selection(id, true),
            Self::MergeDown => doc.merge_down(id),
            Self::Group => doc.group_layer(id),
            Self::Ungroup => return doc.ungroup(id),
            Self::Rasterize => return doc.rasterize(id),
            Self::ToSmart => return doc.convert_to_smart(id),
            Self::FromBackground => doc.layer_from_background("Layer 0"),
            Self::AddMask => {
                if !add_mask(doc, id, MaskStart::RevealSelection) {
                    return add_mask(doc, id, MaskStart::RevealAll);
                }
                select::deselect(doc);
                return true;
            }
            Self::DeleteMask => return remove_mask(doc, id),
            Self::ApplyMask => return apply_mask(doc, id),
            Self::InvertMask => return invert_mask(doc, id),
            _ => return pixels::clear(doc, id),
        };
        if made.is_some() {
            doc.active = made;
        }
        made.is_some()
    }
}
