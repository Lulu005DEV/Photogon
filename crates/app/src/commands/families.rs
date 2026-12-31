//! Command families that several modules match on. Declared first with
//! `#[macro_use]` so the macros are in scope for every sibling module.

/// Adjustments and filters that only act on pixels. (Invert also acts on masks.)
macro_rules! effect_commands {
    () => {
        C::BrightnessContrast
            | C::Levels
            | C::Curves
            | C::Exposure
            | C::Vibrance
            | C::HueSaturation
            | C::ColorBalance
            | C::BlackWhite
            | C::GradientMap
            | C::Desaturate
            | C::Threshold
            | C::Posterize
            | C::PhotoFilter
            | C::ChannelMixer
            | C::SelectiveColor
            | C::ColorLookup
            | C::ReplaceColor
            | C::Equalize
            | C::AutoTone
            | C::AutoContrast
            | C::AutoColor
            | C::FilterGallery
            | C::MatchColor
            | C::Liquify
            | C::CameraRawFilter
            | C::VanishingPoint
            | C::GaussianBlur
            | C::BoxBlur
            | C::MotionBlur
            | C::SharpenFilter
            | C::UnsharpMask
            | C::HighPass
            | C::AddNoise
            | C::Median
            | C::Mosaic
            | C::Emboss
            | C::FindEdges
            | C::Vignette
    };
}

/// Groups, masks, clipping and layer styles.
macro_rules! composite_commands {
    () => {
        C::NewGroup
            | C::GroupLayers
            | C::UngroupLayers
            | C::ToggleClipping
            | C::MaskRevealAll
            | C::MaskHideAll
            | C::MaskRevealSelection
            | C::MaskHideSelection
            | C::MaskInvert
            | C::MaskToggle
            | C::MaskApply
            | C::MaskDelete
            | C::LayerStyle
            | C::CopyStyle
            | C::PasteStyle
            | C::ClearStyle
            | C::DefinePattern
            | C::BlendingOptions
            | style_commands!()
            | C::ConvertToSmart
            | C::NewArtboard
            | C::ArtboardFromLayers
            | C::NewFillSolid
            | C::NewFillGradient
            | C::NewFillPattern
    };
}

/// The newer Select menu commands.
macro_rules! select_more_commands {
    () => {
        C::SelectGrow
            | C::SelectSimilar
            | C::SelectSmooth
            | C::SelectBorder
            | C::TransformSelection
            | C::ColourRange
            | C::FocusArea
            | C::SelectAndMask
            | C::SelectSubject
            | C::SelectSky
            | C::RemoveBackground
            | C::QuickMask
    };
}

/// Mask commands that work with paths, other layers and the overlay.
macro_rules! mask_more_commands {
    () => {
        C::MaskFromPath | C::MaskMoveDown | C::MaskCopyDown | C::MaskOverlay
    };
}

/// Commands for the active text layer.
macro_rules! type_commands {
    () => {
        C::TextWarp
            | C::TextAttachPath
            | C::TextDetachPath
            | C::TextToShape
            | C::TextToWorkPath
            | C::TextToParagraph
            | C::TextToPoint
            | C::FindReplaceText
            | C::CheckSpelling
            | C::PasteLorem
    };
}

/// Shape layer commands.
macro_rules! shape_commands {
    () => {
        C::ShapeAdd | C::ShapeSubtract | C::ShapeIntersect | C::ShapeExclude | C::DefineCustomShape
    };
}

/// Transform modes, image rotation and trimming.
macro_rules! transform_commands {
    () => {
        C::RotateCanvasAny
            | C::ImageDuplicate
            | C::TrimImage
            | C::RevealAll
            | C::ContentAwareScale
            | C::TransformScale
            | C::TransformRotate
            | C::TransformSkew
            | C::TransformDistort
            | C::TransformPerspective
            | C::TransformWarp
            | C::PuppetWarp
            | C::PerspectiveWarp
            | C::TransformSelectionHandles
            | C::ViewResetRotation
    };
}

/// Rulers, guides, the grid and snapping. They change the view, not the
/// picture, so they work while a preview is on screen (except the two that
/// change the guides in the document).
macro_rules! guide_commands {
    () => {
        C::ViewRulers
            | C::ViewGuides
            | C::LockGuides
            | C::NewGuide
            | C::ClearGuides
            | C::ViewGrid
            | C::SnapOn
            | C::SnapGuides
            | C::SnapGrid
            | C::SnapLayers
            | C::SnapSlices
            | C::SnapBounds
            | C::SmartGuides
            | C::ViewExtras
            | C::ShowLayerEdges
            | C::ShowSelectionEdges
            | C::ShowTargetPath
            | C::ShowNotes
            | C::ShowSlices
            | C::ShowPixelGrid
            | C::NewGuideLayout
            | C::GuidesFromShape
    };
}

/// The window itself: screen modes, hidden panels, Quick Compare, the task
/// bar, interface size, and the dialogs about the interface. None of them
/// change a picture, so they work with no picture open.
macro_rules! interface_commands {
    () => {
        C::CycleScreenMode
            | C::ScreenStandard
            | C::ScreenFullMenus
            | C::ScreenFull
            | C::HidePanels
            | C::HideSidePanels
            | C::QuickCompare
            | C::ContextTaskBar
            | C::UiLarger
            | C::UiSmaller
            | C::UiReset
            | C::EditToolbar
            | C::ShortcutList
            | C::ColorSettings
            | C::SaveTestReport
            | C::CheckForUpdates
            | C::AboutPhotogon
            | C::ToolKeys
            | C::CustomizeMenus
            | C::TileSideBySide
            | C::TileStacked
            | C::SecondView
            | C::NewViewWindow
            | C::SinglePane
            | C::TabToWindow
            | C::TabToMain
    };
}

/// Batch, Image Processor, scripts and variables (0.2 Phase 10).
macro_rules! automate_commands {
    () => {
        C::Batch | C::ImageProcessor | C::RunScript | C::DefineVariables
    };
}

/// Opening and closing one panel. None of them change a picture.
macro_rules! panel_commands {
    () => {
        C::PanelBrushSettings | C::PanelColor | C::PanelLayers | C::PanelInfo | C::PanelActions
    };
}
