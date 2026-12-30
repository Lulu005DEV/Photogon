//! Photomerge, and the files for Merge to HDR Pro.

use egui::{Context, Ui};
use photogon_core::stacking::{Layout, Merge, load_stack, photomerge as merged};

use crate::app::PhotogonApp;
use crate::dialogs::file_list::FileList;
use crate::dialogs::{Outcome, frame_sized};

#[derive(Default)]
pub struct MergeDialog {
    pub list: FileList,
    pub how: Merge,
}

pub(in crate::dialogs) fn photomerge(
    app: &mut PhotogonApp,
    ctx: &Context,
    d: &mut MergeDialog,
) -> Outcome {
    let choice = frame_sized(ctx, "Photomerge", "OK", 640.0, |ui| {
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(150.0);
                ui.strong("Layout");
                for (layout, name, tip) in Layout::ALL {
                    ui.radio_value(&mut d.how.layout, layout, name)
                        .on_hover_text(tip);
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                d.list.show(app, ui, 190.0);
                options(ui, &mut d.how);
            });
        });
    });
    match choice {
        Some(true) if !d.list.has(2) => Outcome::Keep,
        Some(true) => {
            run(app, ctx, d);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn options(ui: &mut Ui, how: &mut Merge) {
    ui.checkbox(&mut how.blend, "Blend Images Together")
        .on_hover_text("Gives each layer a mask, with seams where the pictures look alike");
    ui.checkbox(&mut how.vignette, "Vignette Removal")
        .on_hover_text("Evens out darker corners before merging");
    ui.checkbox(&mut how.distortion, "Geometric Distortion Correction")
        .on_hover_text("Takes out the bend of a wide lens");
    ui.checkbox(&mut how.fill, "Content-Aware Fill Transparent Areas")
        .on_hover_text("Fills the empty edges from the picture, on a layer of its own");
}

fn run(app: &mut PhotogonApp, ctx: &Context, d: &mut MergeDialog) {
    let (files, how) = (std::mem::take(&mut d.list.files), d.how);
    let fonts = app.fonts.clone();
    app.jobs.spawn(ctx, "Photomerge", move || {
        let result =
            load_stack(&files)
                .map_err(|e| e.to_string())
                .and_then(|(mut doc, mut notes)| {
                    let ids = doc.root().to_vec();
                    let more = merged(&mut doc, &ids, &how, &mut fonts.library())
                        .map_err(|e| e.to_string())?;
                    notes.extend(more);
                    Ok((doc, notes))
                });
        Box::new(move |app: &mut PhotogonApp| match result {
            Ok((doc, notes)) => {
                app.new_untitled(doc);
                if let Some(tab) = app.tab_mut() {
                    tab.mark_unsaved();
                }
                app.warn("Photomerge", notes);
            }
            Err(e) => app.warn("The pictures could not be merged", vec![e]),
        })
    });
}

#[derive(Default)]
pub struct HdrFiles {
    pub list: FileList,
    pub align: Align,
}

/// Whether the pictures are laid on each other first. On, to begin with.
pub struct Align(pub bool);

impl Default for Align {
    fn default() -> Self {
        Self(true)
    }
}

pub(in crate::dialogs) fn hdr(app: &mut PhotogonApp, ctx: &Context, d: &mut HdrFiles) -> Outcome {
    let choice = frame_sized(ctx, "Merge to HDR Pro", "OK", 460.0, |ui| {
        ui.label("Pictures of one scene, from dark to light.");
        ui.add_space(4.0);
        d.list.show(app, ui, 170.0);
        ui.checkbox(
            &mut d.align.0,
            "Attempt to Automatically Align Source Images",
        );
    });
    match choice {
        Some(true) if !d.list.has(2) => Outcome::Keep,
        Some(true) => {
            crate::stage::hdr::load(app, ctx, std::mem::take(&mut d.list.files), d.align.0);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
