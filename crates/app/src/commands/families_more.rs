//! More command families, for the layer commands of 0.3 Phase 5. See
//! `families.rs`.

/// The effects in the Layer Style menu. Each opens Layer Style on its page.
macro_rules! style_commands {
    () => {
        C::StyleBevel
            | C::StyleStroke
            | C::StyleInnerShadow
            | C::StyleInnerGlow
            | C::StyleSatin
            | C::StyleColorOverlay
            | C::StyleGradientOverlay
            | C::StylePatternOverlay
            | C::StyleOuterGlow
            | C::StyleDropShadow
    };
}

/// Picking and arranging layers from the keyboard, matting, vector masks
/// (0.3 Phase 5).
macro_rules! layer_more_commands {
    () => {
        C::BringToFront
            | C::SendToBack
            | C::ReverseLayers
            | C::SelectAbove
            | C::SelectBelow
            | C::AddAbove
            | C::AddBelow
            | C::SelectTop
            | C::SelectBottom
            | C::SelectLinked
            | C::BlendNext
            | C::BlendPrevious
            | C::HideLayers
            | C::RenameLayer
            | C::NewGroupDialog
            | C::GroupFromLayers
            | C::Defringe
            | C::RemoveBlackMatte
            | C::RemoveWhiteMatte
            | C::SmartViaCopy
            | C::DeselectLayers
            | C::TidyLayers
            | C::FindLayers
            | C::IsolateLayers
    };
}

/// The File menu's Export, Scripts and Open as Smart Object, and lining up
/// and blending several pictures (0.3 Phase 9).
macro_rules! file_more_commands {
    () => {
        C::OpenAsSmart
            | C::OpenAs
            | C::PlaceLinked
            | C::ReplaceContents
            | C::EditContents
            | C::UpdateLinked
            | C::EmbedLinked
            | C::SaveForWeb
            | C::ExportPreferences
            | C::ExportArtboards
            | C::LayersToFiles
            | C::CompsToFiles
            | C::LoadStack
            | C::Photomerge
            | C::MergeHdr
            | C::ContactSheet
            | C::PdfPresentation
            | C::FitImage
            | C::CropPhotos
            | C::AutoAlign
            | C::AutoBlend
    };
}

macro_rules! vector_mask_commands {
    () => {
        C::VectorMaskReveal
            | C::VectorMaskHide
            | C::VectorMaskPath
            | C::VectorMaskToggle
            | C::VectorMaskRasterize
            | C::VectorMaskDelete
    };
}

/// Smart objects and their filters (0.3 Phase 15).
macro_rules! proof_commands {
    () => {
        C::ProofSetup
            | C::ProofPress
            | C::ProofCyan
            | C::ProofMagenta
            | C::ProofYellow
            | C::ProofBlack
            | C::ProofCmy
            | C::ProofScreen
            | C::ProofProtanopia
            | C::ProofDeuteranopia
    };
}

macro_rules! smart_commands {
    () => {
        C::ExportContents
            | C::EmbedAllLinked
            | C::ResetTransform
            | C::ConvertToLayers
            | C::ConvertToFrame
            | C::FrameFromLayers
            | C::RemoveFrame
            | C::EmptyFrame
            | C::SmartFiltersToggle
            | C::SmartFiltersClear
            | C::FilterMaskAdd
            | C::FilterMaskToggle
    };
}

/// Styles made into layers and pixels, and clearing up (0.3 Phase 22).
macro_rules! tidying_commands {
    () => {
        C::StyleGlobalLight
            | C::StyleToLayers
            | C::StyleHideAll
            | C::StyleScale
            | C::RasterizeStyle
            | C::RasterizeAll
            | C::DeleteHidden
            | C::DeleteEmpty
            | C::FlattenStyles
            | C::FlattenMasks
            | C::Decontaminate
            | C::ExportLookup
            | C::PurgeClipboard
            | C::PurgeHistories
            | C::PurgeAll
    };
}

/// Selections from what the picture's own channels show.
macro_rules! channel_load_commands {
    () => {
        C::LoadLuminosity | C::LoadChannel1 | C::LoadChannel2 | C::LoadChannel3 | C::LoadChannel4
    };
}

/// Adjustments that are only made as layers (0.3 Phase 16).
macro_rules! new_adjustment_commands {
    () => {
        C::Light | C::ColorAndVibrance | C::ClarityDehaze | C::GrainLayer
    };
}

/// What a default shortcut of its own calls for (0.3 Phase 22).
macro_rules! keyed_commands {
    () => {
        C::PreviousScreenMode
            | C::FreeTransformCopy
            | C::AdaptiveWideAngle
            | C::LensCorrection
            | C::FillHistory
            | C::QuickExportLayer
            | C::ExportLayers
    };
}
