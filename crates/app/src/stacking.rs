//! Lining up and blending several layers, and loading files into a stack.

use std::path::PathBuf;

use egui::Context;
use photogon_core::stacking::{
    BlendMethod, Projection, StackMode, auto_align, auto_blend, into_one, load_stack,
};
use photogon_core::{Document, LayerId, LayerKind};

use crate::app::PhotogonApp;
use crate::session::Tab;

/// The picked layers that hold pictures, bottom first.
pub fn chosen(tab: &Tab) -> Vec<LayerId> {
    let fits = |id: &LayerId| {
        tab.doc.layer(*id).is_some_and(|l| {
            matches!(l.props.kind, LayerKind::Raster | LayerKind::Smart(_))
                && !l.props.locks.pixels
                && !l.pixel_bounds().is_empty()
        })
    };
    tab.linked_targets().into_iter().filter(fits).collect()
}

/// A Background can neither move nor have a mask.
fn unlock(doc: &mut Document, ids: &[LayerId]) {
    if ids.iter().any(|&id| doc.is_background(id)) {
        doc.layer_from_background("Layer 0");
    }
}

/// What to do with the files once they are layers.
#[derive(Clone, Copy, Debug, Default)]
pub struct StackPlan {
    pub align: bool,
    pub smart: bool,
    pub mode: StackMode,
}

impl PhotogonApp {
    pub fn align_layers(&mut self, ctx: &Context, how: Projection) {
        let Some(tab) = self.tab() else {
            return;
        };
        let (ids, id) = (chosen(tab), tab.id);
        let fonts = self.fonts.clone();
        self.edit_job_missing(
            ctx,
            "Auto-Align Layers",
            "the layers have too little in common. Neighboring pictures should overlap by about 40%.",
            move |doc| {
                unlock(doc, &ids);
                let left = auto_align(doc, &ids, how, &mut fonts.library()).ok()?;
                let note = |name: String| format!("{name} matched nothing and stayed where it was.");
                Some(left.into_iter().map(note).collect())
            },
        );
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.view.fit_pending = true;
        }
    }

    pub fn blend_layers(&mut self, ctx: &Context, method: BlendMethod, even: bool) {
        let Some(tab) = self.tab() else {
            return;
        };
        let ids = chosen(tab);
        self.edit_job(ctx, "Auto-Blend Layers", move |doc| {
            unlock(doc, &ids);
            auto_blend(doc, &ids, method, even).is_ok()
        });
    }

    /// Opens `files` as the layers of one new document.
    pub fn load_stack(&mut self, ctx: &Context, files: Vec<PathBuf>, plan: StackPlan) {
        let fonts = self.fonts.clone();
        let label = format!("Loading {} files into a stack", files.len());
        self.jobs.spawn(ctx, label, move || {
            let result = load_stack(&files).map(|(mut doc, mut notes)| {
                let ids = doc.root().to_vec();
                if plan.align {
                    let done = auto_align(&mut doc, &ids, Projection::Auto, &mut fonts.library());
                    match done {
                        Ok(left) => notes.extend(
                            left.iter()
                                .map(|n| format!("{n} matched none of the others.")),
                        ),
                        Err(e) => notes.push(e.to_string()),
                    }
                }
                if plan.smart {
                    into_one(&mut doc, &ids, plan.mode, "Stack");
                }
                (doc, notes)
            });
            Box::new(move |app: &mut PhotogonApp| match result {
                Ok((doc, notes)) => {
                    app.new_untitled(doc);
                    if let Some(tab) = app.tab_mut() {
                        tab.mark_unsaved();
                    }
                    app.warn("Loaded with some changes", notes);
                }
                Err(e) => app.warn("Could not load the files", vec![e.to_string()]),
            })
        });
    }

    /// Crop and Straighten Photos: each photo of a scan as a document of its
    /// own.
    pub fn crop_photos(&mut self, ctx: &Context) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        tab.finish_gesture();
        let (doc, name) = (tab.doc.clone(), tab.name.clone());
        let fonts = self.fonts.clone();
        self.jobs.spawn(ctx, "Crop and Straighten Photos", move || {
            let found = photogon_core::transform::crop_photos(&doc, &mut fonts.library());
            Box::new(move |app: &mut PhotogonApp| {
                if found.is_empty() {
                    app.notice("No photos were found on a plain ground.");
                }
                let stem = name.rsplit_once('.').map_or(name.as_str(), |n| n.0);
                for (n, doc) in found.into_iter().enumerate() {
                    app.new_named(doc, Some(format!("{stem} copy {}", n + 1)));
                    if let Some(tab) = app.tab_mut() {
                        tab.mark_unsaved();
                    }
                }
            })
        });
    }
}
