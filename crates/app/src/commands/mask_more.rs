//! More mask commands: a path as a mask, moving or copying a mask to the
//! layer below, and the red mask overlay.

use photogon_core::doc::move_mask;
use photogon_core::vector::pen;

use super::Command;
use crate::app::PhotogonApp;

pub(super) fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let Some(tab) = app.tab() else {
        return false;
    };
    let Some(layer) = tab.doc.active_layer() else {
        return false;
    };
    match command {
        C::MaskFromPath => app.tools.pen.current(tab).is_some_and(|p| !p.is_empty()),
        C::MaskMoveDown | C::MaskCopyDown => {
            layer.mask.is_some() && tab.doc.below(layer.id).is_some()
        }
        _ => layer.mask.is_some(),
    }
}

impl PhotogonApp {
    pub(super) fn run_mask_more(&mut self, command: Command) {
        use Command as C;
        let path = self
            .tab()
            .and_then(|t| self.tools.pen.current(t))
            .filter(|p| !p.is_empty());
        let Some(tab) = self.tabs.get_mut(self.current) else {
            return;
        };
        let Some(id) = tab.doc.active else {
            return;
        };
        match command {
            C::MaskFromPath => {
                let Some(path) = path else {
                    return;
                };
                let done = tab.edit("Add Vector Mask from Path", |doc| {
                    pen::to_mask(doc, id, &path)
                });
                if done {
                    tab.paint_mask(id);
                } else {
                    self.status = "The path has no area to make a mask from.".into();
                }
            }
            C::MaskMoveDown | C::MaskCopyDown => {
                let Some(below) = tab.doc.below(id) else {
                    return;
                };
                let copy = command == C::MaskCopyDown;
                let label = if copy {
                    "Duplicate Layer Mask"
                } else {
                    "Move Layer Mask"
                };
                if tab.edit(label, |doc| move_mask(doc, id, below, copy)) {
                    tab.doc.active = Some(below);
                    tab.paint_mask(below);
                }
            }
            C::MaskOverlay => {
                let aids = &mut tab.proof.aids;
                aids.mask_overlay = if aids.mask_overlay == Some(id) {
                    None
                } else {
                    Some(id)
                };
            }
            _ => {}
        }
    }
}
