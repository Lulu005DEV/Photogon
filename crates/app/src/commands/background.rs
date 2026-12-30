//! The Background layer's commands, and the ones it rules out.

use photogon_core::LayerKind;

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, NewLayer};

/// Commands the active Background layer cannot take, as in Photoshop: it
/// stays at the bottom, has no style and its locks are fixed.
pub(super) fn blocked(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let Some(tab) = app.tab() else {
        return false;
    };
    let Some(active) = tab.doc.active else {
        return false;
    };
    let on_background = tab.doc.is_background(active);
    match command {
        C::RaiseLayer
        | C::GroupLayers
        | C::LayerStyle
        | C::LockTransparency
        | C::LockPixels
        | C::LockPosition
        | C::LockAll => on_background,
        // Nothing can go below the Background.
        C::LowerLayer => {
            on_background
                || tab
                    .doc
                    .below(active)
                    .is_some_and(|b| tab.doc.is_background(b))
        }
        _ => false,
    }
}

pub(super) fn enabled(command: Command, app: &PhotogonApp) -> bool {
    let Some(tab) = app.tab() else {
        return false;
    };
    let doc = &tab.doc;
    match command {
        Command::LayerFromBackground => doc.background().is_some(),
        Command::BackgroundFromLayer => {
            doc.background().is_none()
                && doc.active.is_some_and(|id| {
                    doc.root().contains(&id)
                        && doc
                            .layer(id)
                            .is_some_and(|l| matches!(l.props.kind, LayerKind::Raster))
                })
        }
        _ => false,
    }
}

impl PhotogonApp {
    pub(super) fn run_background(&mut self, command: Command) {
        match command {
            Command::LayerFromBackground => {
                self.dialog = Some(Dialog::NewLayer(NewLayer::for_background()));
            }
            Command::BackgroundFromLayer => {
                if let Some(tab) = self.tab_mut()
                    && let Some(id) = tab.doc.active
                {
                    tab.edit("Background from Layer", |doc| doc.background_from_layer(id));
                }
            }
            _ => {}
        }
    }
}
