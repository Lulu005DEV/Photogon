//! More command families. Which of them can run is asked in `enabled`, and
//! `run` hands them out.

/// Linking, lining up, locking and copying layers.
macro_rules! arrange_commands {
    () => {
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
            | C::PasteLayers
    };
}

/// Merging, stamping and copying within the stack.
macro_rules! stack_commands {
    () => {
        C::Reselect
            | C::LayerViaCopy
            | C::LayerViaCut
            | C::MergeSelected
            | C::MergeVisible
            | C::StampVisible
            | C::StampSelected
    };
}

/// Files, windows, brushes and presets.
macro_rules! extra_commands {
    () => {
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
            | C::NewPatternTile
    };
}
