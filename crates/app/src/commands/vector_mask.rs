//! Layer > Vector Mask.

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
    let has = layer.props.vector_mask.is_some();
    match command {
        C::VectorMaskReveal | C::VectorMaskHide => !has,
        C::VectorMaskPath => !has && app.tools.pen.saved(tab).is_some_and(|p| !p.is_empty()),
        _ => has,
    }
}

impl PhotogonApp {
    pub(super) fn run_vector_mask(&mut self, command: Command) {
        use Command as C;
        let path = self
            .tab()
            .and_then(|t| self.tools.pen.saved(t))
            .filter(|_| command == C::VectorMaskPath)
            .cloned();
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let Some(id) = tab.doc.active else {
            return;
        };
        match command {
            C::VectorMaskReveal | C::VectorMaskHide | C::VectorMaskPath => {
                let hide = command == C::VectorMaskHide;
                let done = tab.edit("Add Vector Mask", |doc| {
                    doc.add_vector_mask(id, hide, path.as_ref())
                });
                if done {
                    (tab.vector_of, tab.mask_of) = (Some(id), None);
                }
            }
            C::VectorMaskToggle => {
                tab.edit("Toggle Vector Mask", |doc| {
                    let mask = doc.layer_mut(id).and_then(|l| l.props.vector_mask.as_mut());
                    if let Some(mask) = mask {
                        mask.disabled = !mask.disabled;
                    }
                });
            }
            C::VectorMaskRasterize => {
                tab.edit("Rasterize Vector Mask", |doc| {
                    doc.layer_mut(id).is_some_and(|l| l.bake_vector_mask())
                });
                tab.paint_mask(id);
            }
            _ => {
                tab.edit("Delete Vector Mask", |doc| {
                    if let Some(l) = doc.layer_mut(id) {
                        l.props.vector_mask = None;
                    }
                });
                tab.vector_of = None;
            }
        }
    }
}
