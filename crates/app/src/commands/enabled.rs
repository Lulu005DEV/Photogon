//! When each command is available.

use photogon_core::LayerKind;
use photogon_core::mode::plates_for;

use super::{Command, arrange, composite, effects, extra, mask_more, select_more, stack};
use crate::app::PhotogonApp;

/// The active layer exists and its position is not locked. The Background
/// counts while there is a selection: its selected pixels can move.
pub(super) fn movable(app: &PhotogonApp) -> bool {
    app.tab()
        .is_some_and(|t| t.doc.active.is_some_and(|id| t.doc.can_transform(id)))
}

impl Command {
    /// Unavailable commands are shown greyed out.
    pub fn enabled(self, app: &PhotogonApp) -> bool {
        use Command as C;
        let zoom = matches!(
            self,
            C::ZoomIn
                | C::ZoomOut
                | C::ZoomFit
                | C::ZoomActual
                | C::ZoomDouble
                | C::PrintSize
                | C::ZoomLayers
                | C::ViewFlip
                | C::PatternPreview
                | C::ShowComposite
                | C::ShowChannel1
                | C::ShowChannel2
                | C::ShowChannel3
                | C::ShowChannel4
                | C::ProofColours
                | C::GamutWarning
                | C::ViewResetRotation
                | proof_commands!()
        ) || matches!(self, guide_commands!() if !matches!(self, C::NewGuide | C::ClearGuides | C::NewGuideLayout | C::GuidesFromShape))
            || matches!(self, panel_commands!());
        // While a preview is on screen only the view may change. A waiting
        // gradient is the exception: any command applies it first.
        if app.preview.is_some() && app.gradient.is_none() && !zoom {
            return false;
        }
        if let Some(tab) = app.tab()
            && super::gate::blocked(self, &tab.doc)
        {
            return false;
        }
        if super::background::blocked(self, app) {
            return false;
        }
        if super::pixels_first::offers(app, self) {
            return true;
        }
        match self {
            C::New | C::Open | C::Quit | panel_commands!() => true,
            C::LayerFromBackground | C::BackgroundFromLayer => {
                super::background::enabled(self, app)
            }
            C::Rasterize => app.tab().is_some_and(|t| {
                t.doc.active_layer().is_some_and(|l| {
                    matches!(
                        l.props.kind,
                        LayerKind::Text(_)
                            | LayerKind::Shape(_)
                            | LayerKind::Fill(_)
                            | LayerKind::Smart(_)
                    )
                })
            }),
            C::ModeEight | C::ModeSixteen | C::ModeFloat => {
                let to = super::mode::depth_of(self);
                app.tab().is_some_and(|t| Some(t.doc.depth) != to)
            }
            C::LinearLight => app
                .tab()
                .is_some_and(|t| t.doc.depth == photogon_core::Depth::Float && !t.doc.is_light()),
            C::ModeRgb
            | C::ModeGray
            | C::ModeDuotone
            | C::ModeIndexed
            | C::ModeBitmap
            | C::ModeLab
            | C::ModeCmyk
            | C::ModeMultichannel => app
                .tab()
                .is_some_and(|t| super::mode::reachable(self, &t.doc)),
            C::AssignProfile | C::ConvertProfile | C::ProofColours | C::GamutWarning => {
                app.tab().is_some()
            }
            proof_commands!() => app.tab().is_some(),
            C::ChannelNew | C::ChannelNewSpot | C::Calculations => app.tab().is_some(),
            C::Trap => {
                super::effects::has_target(app)
                    && app.tab().is_some_and(|t| t.mask_target().is_none())
            }
            C::ApplyImage => app.tab().is_some_and(|t| {
                t.doc.active_layer().is_some_and(|l| {
                    matches!(l.props.kind, LayerKind::Raster) && !l.props.locks.pixels
                })
            }),
            C::SaveSelection => app.tab().is_some_and(|t| t.doc.selection.is_some()),
            C::LoadSelection => app
                .tab()
                .is_some_and(|t| !t.main_doc().channels().is_empty()),
            C::ChannelDuplicate => app.tab().is_some_and(|t| {
                let own = t.proof.plate.is_some() || t.chosen_channel().is_some();
                own || t.chosen_sheet().is_some()
            }),
            C::ChannelOptions | C::ChannelDelete | C::ChannelInvert => app
                .tab()
                .is_some_and(|t| t.chosen_channel().is_some() || t.chosen_sheet().is_some()),
            keyed_commands!() => super::keyed::enabled(self, app),
            channel_load_commands!() => app.tab().is_some_and(|t| {
                let plates = plates_for(&t.main_doc().info.mode);
                super::channels::load_of(self).is_none_or(|i| i < plates.len())
            }),
            select_more_commands!() => select_more::enabled(self, app),
            type_commands!() => super::typing::enabled(self, app),
            shape_commands!() => super::shapes::enabled(self, app),
            transform_commands!() => super::transforms::enabled(self, app),
            guide_commands!() => super::guides::enabled(self, app),
            interface_commands!() => super::interface::enabled(self, app),
            automate_commands!() => super::automate::enabled(self, app),
            mask_more_commands!() => mask_more::enabled(self, app),
            file_more_commands!() => super::file_more::enabled(self, app),
            smart_commands!() => super::smart::enabled(self, app),
            new_adjustment_commands!() => {
                app.tab()
                    .is_some_and(|t| !super::gate::blocked(self, &t.doc))
                    && app.preview.is_none()
            }
            vector_mask_commands!() => super::vector_mask::enabled(self, app),
            layer_more_commands!() => super::layer_more::enabled(self, app),
            tidying_commands!() => super::tidying::enabled(self, app),
            C::FreeTransform => {
                !app.jobs.is_busy() && (movable(app) || crate::transforming::path::ready(app))
            }
            C::LayerClockwise
            | C::LayerCounterClockwise
            | C::LayerHalfTurn
            | C::LayerFlipHorizontal
            | C::LayerFlipVertical => movable(app),
            effect_commands!() => {
                (effects::has_target(app) || effects::smart_target(app, self))
                    && super::effects_more::possible(app, self)
            }
            // Invert also works on a mask.
            C::Invert => {
                app.tab().is_some_and(|t| t.mask_target().is_some())
                    || effects::has_target(app)
                    || effects::smart_layer(app)
            }
            C::LastFilter => {
                app.last_filter.is_some() && (effects::has_target(app) || effects::smart_layer(app))
            }
            composite_commands!() => composite::enabled(self, app),
            // The system clipboard is only read when pasting, so these stay
            // on; with nothing to paste the status bar says so.
            C::Paste | C::PasteInPlace | C::CopyMerged => app.tab().is_some(),
            C::PasteInto | C::PasteOutside => app.tab().is_some_and(|t| t.doc.selection.is_some()),
            C::Clear
            | C::Cut
            | C::CropToSelection
            | C::Deselect
            | C::Feather
            | C::Expand
            | C::Contract => app.tab().is_some_and(|t| t.doc.selection.is_some()),
            C::StrokeDialog | C::ContentAwareFill => {
                app.tab().is_some_and(|t| t.doc.selection.is_some())
            }
            C::Fade => app.tab().is_some_and(crate::dialogs::FadeDialog::possible),
            C::ToggleLastState => app
                .tab()
                .is_some_and(|t| t.history.can_undo() || t.history.can_redo()),
            C::TransformAgain | C::TransformAgainCopy => {
                !app.jobs.is_busy() && app.tab().is_some_and(|t| t.last_transform.is_some())
            }
            C::Copy
            | C::FillForeground
            | C::FillBackground
            | C::FillForegroundKeep
            | C::FillBackgroundKeep
            | C::FillDialog
            | C::SelectOpaque => app.tab().is_some_and(|t| t.doc.active.is_some()),
            // A gradient still waiting on the canvas can be undone too.
            C::Undo => app.gradient.is_some() || app.tab().is_some_and(|t| t.history.can_undo()),
            C::Redo => app.tab().is_some_and(|t| t.history.can_redo()),
            C::LinkLayers
            | C::UnlinkLayers
            | C::AlignLeft
            | C::AlignHCenter
            | C::AlignRight
            | C::AlignTop
            | C::AlignVCenter
            | C::AlignBottom
            | C::DistributeHCenters
            | C::DistributeVCenters
            | C::DistributeHSpacing
            | C::DistributeVSpacing
            | C::LockTransparency
            | C::LockPixels
            | C::LockPosition
            | C::LockAll
            | C::SelectAllLayers
            | C::CopyLayers
            | C::PasteLayers => arrange::enabled(self, app),
            C::Reselect
            | C::LayerViaCopy
            | C::LayerViaCut
            | C::MergeSelected
            | C::MergeVisible
            | C::StampVisible
            | C::StampSelected => stack::enabled(self, app),
            C::DuplicateLayer | C::DeleteLayer | C::RaiseLayer | C::LowerLayer => {
                app.tab().is_some_and(|t| t.doc.active.is_some())
            }
            C::MergeDown => app.tab().is_some_and(|t| {
                t.targets().len() > 1 || t.doc.active.and_then(|a| t.doc.below(a)).is_some()
            }),
            C::CommandSearch
            | C::Preferences
            | C::NewLayerDialog
            | C::Revert
            | C::SaveCopy
            | C::PlaceFile
            | C::QuickExport
            | C::ExportSlices
            | C::CloseOthers
            | C::CloseAll
            | C::MoveTabLeft
            | C::MoveTabRight
            | C::NextDocument
            | C::PreviousDocument
            | C::NewSnapshot
            | C::DefineBrushTip
            | C::ImportBrushes
            | C::ImportPresets
            | C::ExportBrushes
            | C::AddPattern
            | C::NewPatternTile => extra::enabled(self, app),
            _ => app.tab().is_some(),
        }
    }
}
