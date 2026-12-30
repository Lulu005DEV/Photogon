//! Frames from layers, shapes and text, and taking them apart again.

use photogon_core::doc::FramePart;
use photogon_core::{LayerId, LayerKind};

use super::Command;
use crate::app::PhotogonApp;
use crate::session::Tab;

pub(super) fn is(command: Command) -> bool {
    use Command as C;
    matches!(
        command,
        C::ConvertToFrame | C::FrameFromLayers | C::RemoveFrame | C::EmptyFrame
    )
}

/// The active layer, if it is a frame with something in it.
fn filled(tab: &Tab) -> Option<LayerId> {
    let layer = tab.doc.active_layer()?;
    layer.frame()?;
    (!tab.doc.is_empty_frame(layer.id)).then_some(layer.id)
}

pub(super) fn enabled(command: Command, tab: &Tab) -> bool {
    use Command as C;
    let layer = tab.doc.active_layer();
    match command {
        C::ConvertToFrame => {
            layer.is_some_and(|l| matches!(l.props.kind, LayerKind::Shape(_) | LayerKind::Text(_)))
        }
        C::FrameFromLayers => {
            let able = |id: &LayerId| {
                let layer = tab.doc.layer(*id);
                layer.is_some_and(|l| l.frame().is_none() && !l.is_background())
                    && photogon_core::transform::transform_bounds_whole(&tab.doc, *id).is_some()
            };
            let targets = tab.targets();
            !targets.is_empty() && targets.iter().all(able)
        }
        _ => filled(tab).is_some(),
    }
}

impl PhotogonApp {
    pub(super) fn run_frames(&mut self, command: Command) {
        use Command as C;
        let fonts = self.fonts.clone();
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let targets = tab.targets();
        let Some(active) = tab.doc.active else {
            return;
        };
        let made = match command {
            C::ConvertToFrame => tab
                .edit("Convert to Frame", |doc| {
                    doc.convert_to_frame(active, &mut fonts.library())
                })
                .then_some(active),
            C::FrameFromLayers => tab.edit("Frame from Layers", |doc| {
                let top = *doc.stacked(&targets).last()?;
                let name = format!("{} Frame", doc.layer(top)?.props.name);
                doc.frame_from_layers(&targets, &name)
            }),
            C::RemoveFrame => tab
                .edit("Remove Frame", |doc| {
                    doc.take_from_frame(active, FramePart::Frame)
                })
                .then_some(active),
            _ => tab
                .edit("Remove Contents", |doc| {
                    doc.take_from_frame(active, FramePart::Content)
                })
                .then_some(active),
        };
        if let Some(id) = made {
            tab.doc.active = Some(id);
            tab.chosen = vec![id];
            tab.part_of = None;
        }
    }
}
