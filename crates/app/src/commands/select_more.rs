//! The 0.2 Select menu: Grow, Similar, Smooth, Border, Transform Selection,
//! Color Range, Focus Area, Select and Mask, Subject, Sky, Remove Background
//! and Quick Mask.

use egui::Context;
use photogon_ai::{Kit, Model};
use photogon_core::doc::set_mask;
use photogon_core::segment::{Image, find_sky, find_subject};
use photogon_core::select::{self, Coverage, SelectOp};
use photogon_core::{Document, LayerKind};

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{
    AmountDialog, AmountKind, Dialog, FocusDialog, RangeDialog, TransformSelDialog,
};
use crate::models;
use crate::tools::quick::unit_coverage;

pub(super) fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let Some(tab) = app.tab() else {
        return false;
    };
    let idle = !app.jobs.is_busy();
    let selected = tab.doc.selection.is_some();
    match command {
        C::SelectGrow | C::SelectSimilar => idle && selected,
        C::SelectSmooth | C::SelectBorder | C::TransformSelection => idle && selected,
        C::RemoveBackground => {
            idle && tab
                .doc
                .active_layer()
                .is_some_and(|l| matches!(l.props.kind, LayerKind::Raster) && l.mask.is_none())
        }
        _ => idle,
    }
}

/// The subject or sky as a selection, with something to tell, or `None` if
/// none was found. The model does it if there is one.
fn find(doc: &Document, sky: bool, kit: Option<&Kit>) -> Option<(Coverage, Vec<String>)> {
    let (mask, notes) = found(doc, sky, kit)?;
    Some((unit_coverage(doc.canvas(), &mask), notes))
}

/// The same as a number from 0 to 1 for each pixel.
pub fn found(doc: &Document, sky: bool, kit: Option<&Kit>) -> Option<(Vec<f32>, Vec<String>)> {
    let image = Image::from_doc(doc, doc.canvas());
    let by_model = kit.map(|kit| match sky {
        true => models::find::sky(kit, &image),
        false => models::find::subject(kit, &image),
    });
    let mut notes = Vec::new();
    let mask = match by_model {
        Some(Ok(mask)) => mask,
        other => {
            if let Some(Err(e)) = other {
                notes.push(models::find::instead(&e.to_string()));
            }
            match sky {
                true => find_sky(&image),
                false => find_subject(&image),
            }
        }
    };
    Some((mask?, notes))
}

impl PhotogonApp {
    pub(super) fn run_select_more(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        if let Some(model) = models::helps(command)
            && self.offer_model(model, Some(command))
        {
            return;
        }
        let (tolerance, all_layers) = {
            let wand = &self.tools.options.wand;
            (wand.tolerance, wand.all_layers)
        };
        match command {
            C::SelectGrow => {
                self.edit_job(ctx, "Grow", move |d| {
                    select::grow_by_colour(d, tolerance, all_layers)
                });
            }
            C::SelectSimilar => {
                self.edit_job(ctx, "Similar", move |d| {
                    select::select_similar(d, tolerance, all_layers)
                });
            }
            C::SelectSmooth => self.amount(AmountKind::Smooth),
            C::SelectBorder => self.amount(AmountKind::Border),
            C::TransformSelection => {
                self.dialog = Some(Dialog::TransformSel(TransformSelDialog::default()));
            }
            C::ColourRange | C::FocusArea => self.picture_dialog(command),
            C::SelectAndMask => crate::refining::begin(self, ctx),
            C::SelectSubject | C::SelectSky => {
                let sky = command == C::SelectSky;
                let (label, missing) = if sky {
                    ("Select sky", "no sky was found.")
                } else {
                    ("Select subject", "no subject was found.")
                };
                let kit = models::helps(command).and_then(|m| self.model(m));
                self.edit_job_missing(ctx, label, missing, move |doc| {
                    let (shape, notes) = find(doc, sky, kit.as_deref())?;
                    select::apply(doc, shape, SelectOp::Replace, 0.0);
                    Some(notes)
                });
            }
            C::RemoveBackground => {
                let kit = self.model(Model::Subject);
                let missing = "no subject was found.";
                self.edit_job_missing(ctx, "Remove Background", missing, move |doc| {
                    let (shape, notes) = find(doc, false, kit.as_deref())?;
                    let mut id = doc.active?;
                    if doc.is_background(id) {
                        // The Background cannot have a mask.
                        id = doc.layer_from_background("Layer 0")?;
                    }
                    set_mask(doc, id, shape.rect, &shape.data);
                    Some(notes)
                });
            }
            C::QuickMask => self.toggle_quick_mask(),
            _ => {}
        }
    }

    fn amount(&mut self, kind: AmountKind) {
        self.dialog = Some(Dialog::Amount(AmountDialog::new(kind)));
    }

    fn picture_dialog(&mut self, command: Command) {
        let first = self.foreground;
        let Some(tab) = self.tab() else {
            return;
        };
        self.dialog = Some(match command {
            Command::ColourRange => Dialog::Range(Box::new(RangeDialog::new(tab, first))),
            _ => Dialog::Focus(Box::new(FocusDialog::new(tab))),
        });
    }

    /// Turns Quick Mask on or off. Leaving it tidies a selection that
    /// covers everything or nothing.
    pub fn toggle_quick_mask(&mut self) {
        let Some(tab) = self.tabs.get_mut(self.current) else {
            return;
        };
        tab.finish_gesture();
        let on = !tab.proof.aids.quick_mask;
        tab.proof.aids.quick_mask = on;
        if !on {
            let changed = tab.doc.selection.is_some() && {
                let mut probe = tab.doc.clone();
                select::tidy(&mut probe)
            };
            if changed {
                tab.edit("Exit Quick Mask", select::tidy);
            }
        }
        self.status = if on && self.settings.view.quick_mask.selected {
            "Quick Mask: paint black to select, white to protect. Press Q to leave.".into()
        } else if on {
            "Quick Mask: paint black to protect, white to select. Press Q to leave.".into()
        } else {
            String::new()
        };
    }
}
