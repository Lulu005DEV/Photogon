//! What Select and Mask leaves behind.

use egui::Context;
use photogon_core::doc::set_mask;
use photogon_core::segment::{decontaminate, fit};
use photogon_core::select::{self, Coverage, SelectOp};
use photogon_core::{Document, LayerId, LayerKind};
use serde::{Deserialize, Serialize};

use super::Session;
use crate::app::PhotogonApp;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Output {
    #[default]
    Selection,
    LayerMask,
    NewLayer,
    NewLayerMask,
    NewDocument,
    NewDocumentMask,
}

impl Output {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::Selection, "Selection"),
        (Self::LayerMask, "Layer Mask"),
        (Self::NewLayer, "New Layer"),
        (Self::NewLayerMask, "New Layer with Layer Mask"),
        (Self::NewDocument, "New Document"),
        (Self::NewDocumentMask, "New Document with Layer Mask"),
    ];

    /// The active layer is copied, so its colors may change.
    pub fn is_new(self) -> bool {
        !matches!(self, Self::Selection | Self::LayerMask)
    }

    fn is_document(self) -> bool {
        matches!(self, Self::NewDocument | Self::NewDocumentMask)
    }

    fn keeps_mask(self) -> bool {
        matches!(self, Self::NewLayerMask | Self::NewDocumentMask)
    }
}

/// A copy of the active layer cut out by `mask`, above the original.
/// `clean` is how much of the background's color is taken out of the edge.
fn cut_out(doc: &mut Document, mask: &[u8], output: Output, clean: Option<f32>) -> Option<LayerId> {
    let canvas = doc.canvas();
    let made = doc.duplicate(doc.active?)?;
    let needs_pixels = clean.is_some() || !output.keeps_mask();
    let raster = |doc: &Document| {
        doc.layer(made)
            .is_some_and(|l| matches!(l.props.kind, LayerKind::Raster))
    };
    if needs_pixels && !raster(doc) {
        doc.rasterize(made);
    }
    doc.layer_mut(made)?.props.background = false;
    if needs_pixels && raster(doc) {
        let before = doc.layer_shown(doc.layer(made)?, canvas);
        let mut px = before.clone();
        if let Some(amount) = clean {
            let (w, h) = (canvas.w as usize, canvas.h as usize);
            decontaminate(&mut px, mask, w, h, amount);
        }
        if clean.is_some() {
            doc.write_look(made, canvas, &before, &px);
        }
        if !output.keeps_mask() {
            let layer = doc.layer_mut(made)?;
            let mut px = layer.read_whole(canvas);
            for (p, &m) in px.iter_mut().zip(mask) {
                p[3] *= f32::from(m) / 255.0;
            }
            layer.write_whole(canvas, &px);
        }
    }
    if output.keeps_mask() || !needs_pixels {
        set_mask(doc, made, canvas, mask);
    }
    doc.active = Some(made);
    Some(made)
}

/// Fits the edge at full size and puts the result where it was asked for.
pub(super) fn run(app: &mut PhotogonApp, ctx: &Context, s: Session) {
    let (settings, output) = (s.prefs.fit(1), s.prefs.output);
    let clean = s.prefs.decontaminate.then_some(s.prefs.amount / 100.0);
    let clean = clean.filter(|_| output.is_new());
    let (image, now) = (s.image.clone(), s.now.clone());
    let refined = move || fit(&image, &now.base, &now.brushed, settings).mask;
    if output.is_document() {
        let (mut doc, title) = (s.doc, "Select and Mask");
        app.jobs.spawn(ctx, title, move || {
            let mask = refined();
            let made = cut_out(&mut doc, &mask, output, clean);
            let clip = made.and_then(|id| doc.copy_layers(&[id]));
            let mut fresh = Document::empty(doc.width, doc.height);
            fresh.info = doc.info.clone();
            fresh.depth = doc.depth;
            let done = clip.is_some_and(|clip| !fresh.paste_layers(&clip).is_empty());
            Box::new(move |app: &mut PhotogonApp| {
                if done {
                    app.new_untitled(fresh);
                } else {
                    app.status = "Select and Mask: there is no layer to copy.".into();
                }
            })
        });
        return;
    }
    let missing = "there is no layer to put it on.";
    app.edit_job_missing(ctx, "Select and Mask", missing, move |doc| {
        let mask = refined();
        let rect = doc.canvas();
        match output {
            Output::Selection if mask.iter().all(|&v| v == 0) => {
                select::deselect(doc);
                return Some(Vec::new());
            }
            Output::Selection => {
                select::apply(doc, Coverage { rect, data: mask }, SelectOp::Replace, 0.0);
                return Some(Vec::new());
            }
            Output::LayerMask => {
                let id = doc.active?;
                if doc.is_background(id) {
                    let name = doc.unique_name("Layer");
                    doc.layer_from_background(&name);
                }
                set_mask(doc, id, rect, &mask);
            }
            _ => {
                let source = doc.active?;
                cut_out(doc, &mask, output, clean)?;
                if let Some(layer) = doc.layer_mut(source) {
                    layer.props.visible = false;
                }
            }
        }
        select::deselect(doc);
        Some(Vec::new())
    });
}
