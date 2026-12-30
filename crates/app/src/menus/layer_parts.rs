//! Parts of the Layer menu that are menus of their own.

use egui::Ui;

use super::{item, items};
use crate::app::PhotogonApp;
use crate::commands::Command;

const MASK_OVERLAY_NOTE: &str =
    "Shows what the mask hides as a red wash. Only the view changes, not the file.";

/// Hide All Effects, or Show when they are hidden.
pub(super) fn effects_name(app: &PhotogonApp) -> &'static str {
    if crate::commands::tidying::effects_shown(app) {
        "Hide All Effects"
    } else {
        "Show All Effects"
    }
}

/// The effects, each opening Layer Style on its page.
pub fn style_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    item(app, ui, C::BlendingOptions);
    ui.separator();
    items(
        app,
        ui,
        &[
            C::StyleBevel,
            C::StyleStroke,
            C::StyleInnerShadow,
            C::StyleInnerGlow,
            C::StyleSatin,
            C::StyleColorOverlay,
            C::StyleGradientOverlay,
            C::StylePatternOverlay,
            C::StyleOuterGlow,
            C::StyleDropShadow,
        ],
    );
}

pub(super) fn new_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    items(app, ui, &[C::NewLayerDialog, C::NewLayer]);
    items(app, ui, &[C::LayerFromBackground, C::BackgroundFromLayer]);
    items(app, ui, &[C::NewGroupDialog, C::GroupFromLayers]);
    items(app, ui, &[C::NewArtboard, C::ArtboardFromLayers]);
    item(app, ui, C::FrameFromLayers);
    ui.separator();
    items(app, ui, &[C::LayerViaCopy, C::LayerViaCut]);
}

pub(super) fn mask_menu(app: &mut PhotogonApp, ui: &mut Ui) {
    use Command as C;
    super::gutter(ui);
    items(app, ui, &[C::MaskRevealAll, C::MaskHideAll]);
    items(app, ui, &[C::MaskRevealSelection, C::MaskHideSelection]);
    ui.separator();
    items(app, ui, &[C::MaskInvert, C::MaskToggle]);
    items(app, ui, &[C::MaskApply, C::MaskDelete]);
    ui.separator();
    items(
        app,
        ui,
        &[C::MaskFromPath, C::MaskMoveDown, C::MaskCopyDown],
    );
    let on = app
        .tab()
        .is_some_and(|t| t.doc.active.is_some() && t.proof.aids.mask_overlay == t.doc.active);
    super::toggle(app, ui, C::MaskOverlay, on, MASK_OVERLAY_NOTE);
}

/// "Create" or "Release", whichever the command would do.
pub(super) fn clip_name(app: &PhotogonApp) -> &'static str {
    let layer = app.tab().and_then(|t| t.doc.active_layer());
    if layer.is_some_and(|l| l.props.clipped) {
        "Release Clipping Mask"
    } else {
        "Create Clipping Mask"
    }
}

pub(super) fn hide_name(app: &PhotogonApp) -> &'static str {
    let layer = app.tab().and_then(|t| t.doc.active_layer());
    if layer.is_some_and(|l| !l.props.visible) {
        "Show Layers"
    } else {
        "Hide Layers"
    }
}
