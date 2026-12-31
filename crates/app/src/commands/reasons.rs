//! Why a menu entry is grey, for its tooltip.

use photogon_core::LayerKind;

use super::{Command, gate};
use crate::app::PhotogonApp;

/// Commands that work on what is selected.
fn needs_selection(command: Command) -> bool {
    use Command as C;
    matches!(
        command,
        C::Clear | C::Cut | C::CropToSelection | C::Deselect | C::Feather | C::Expand
    ) || matches!(
        command,
        C::Contract | C::StrokeDialog | C::PasteInto | C::PasteOutside | C::SaveSelection
    )
}

/// One line that says what is missing, or `None` where it is plain or not
/// known.
pub fn why(command: Command, app: &PhotogonApp) -> Option<&'static str> {
    use Command as C;
    let Some(tab) = app.tab() else {
        return Some("Open or make a picture first.");
    };
    if app.preview.is_some() && app.gradient.is_none() {
        return Some("Finish or cancel what is open first.");
    }
    if let Some(why) = gate::reason(command, &tab.doc) {
        return Some(why);
    }
    if needs_selection(command) && tab.doc.selection.is_none() {
        return Some("Make a selection first.");
    }
    if command == C::DeleteLayer && !tab.doc.can_do_without(&tab.targets()) {
        return Some("A picture keeps at least one layer.");
    }
    if matches!(
        command,
        effect_commands!() | Command::Invert | Command::LastFilter | Command::Trap
    ) {
        return on_layer(app);
    }
    None
}

/// What stops a pixel edit on the active layer.
pub fn on_layer(app: &PhotogonApp) -> Option<&'static str> {
    if app.jobs.is_busy() {
        return Some("Photogon is still working on the last step.");
    }
    let Some(layer) = app.tab().and_then(|t| t.doc.active_layer()) else {
        return Some("Choose a layer first.");
    };
    if !layer.props.visible {
        return Some("The layer is hidden. Switch its eye on first.");
    }
    match layer.props.kind {
        LayerKind::Group { .. } => Some("A group has no pixels of its own. Choose a layer in it."),
        LayerKind::Adjustment(_) => {
            Some("An adjustment layer has no pixels. Choose another layer.")
        }
        _ if layer.props.locks.pixels => Some("The pixels of this layer are locked."),
        _ => None,
    }
}
