//! Spot Healing Brush and Remove: paint over a blemish or an object and the
//! picture is filled with texture found around it, or by a trained model.
//! Neither takes a source.

use std::sync::Arc;

use egui::Context;
use photogon_ai::{Kit, Model};
use photogon_core::paint::{
    Filler, HealMode, Inpaint, Onto, SpotType, Stroke, StrokeKit, StrokeMode, can_paint,
    inpaint_onto, spot_heal,
};

use photogon_core::{Document, LayerId, Plane};

use super::bar::pick;
use super::marked::Marked;
use super::{Phase, Pointer, Tool};
use crate::app::PhotogonApp;
use crate::models::fill::ByModel;

/// The mark shown while the brush is down.
const MARK: [u8; 4] = [255, 40, 90, 150];

fn begin(app: &mut PhotogonApp, p: Pointer) {
    let at = (p.x, p.y);
    let tool = app.tools.current;
    let label = tool.label();
    let wants_model = tool == Tool::Remove && app.tools.options.touch.remove_by_model;
    if wants_model && app.offer_model(Model::Fill, None) {
        return;
    }
    let Some(settings) = app.tools.options.touch.brush(tool) else {
        return;
    };
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    if tab.mask_target().is_some() || tab.proof.aids.quick_mask {
        app.notice(format!("{label} works on pixels, not on masks."));
        return;
    }
    let Some(id) = tab.doc.active.filter(|&id| can_paint(&tab.doc, id)) else {
        app.cannot_paint(label);
        return;
    };
    tab.finish_gesture();
    tab.begin_gesture(tool.step());
    let kit = StrokeKit {
        images: app.tools.images.clone(),
        pen: Some(p.held(&settings)),
        zoom: tab.view.scale(),
        ..StrokeKit::default()
    };
    let mode = StrokeMode::Paint(MARK);
    app.tools.stroke = Stroke::begin_with(&mut tab.doc, id, mode, settings, kit, at);
}

fn finish(app: &mut PhotogonApp, ctx: &Context, mut stroke: Stroke) {
    let removing = app.tools.current == Tool::Remove;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    stroke.finish(&mut tab.doc);
    // The mark was only a preview; the filled result comes from the job.
    tab.cancel_gesture();
    let (id, coverage) = (stroke.layer(), stroke.coverage());
    let gathers = removing && !app.tools.options.touch.remove_each;
    let away = ctx.input(|i| i.modifiers.alt);
    match app
        .tools
        .marked
        .as_mut()
        .filter(|m| gathers && m.layer == id)
    {
        Some(marked) => marked.join(coverage, !away),
        None => app.tools.marked = Some(Marked::new(tab.id, id, coverage.clone())),
    }
    if !gathers {
        take_away(app, ctx);
    }
}

/// Fills what was marked with what is around it.
pub(super) fn take_away(app: &mut PhotogonApp, ctx: &Context) {
    let removing = app.tools.current == Tool::Remove;
    let label = if removing {
        "Remove Tool"
    } else {
        "Spot Healing Brush"
    };
    let o = &app.tools.options.touch;
    let (kind, mode) = (o.spot_type, o.spot_mode);
    let all = if removing {
        o.remove_all_layers
    } else {
        o.spot_all_layers
    };
    let Some(marked) = &mut app.tools.marked else {
        return;
    };
    marked.working = true;
    let (id, coverage) = (marked.layer, marked.cover.clone());
    // What is around a small spot is all it takes, and that is much quicker.
    let bounds = coverage.content_bounds();
    let large = bounds.w.max(bounds.h) >= LARGE;
    let by_model = match removing {
        true => app.tools.options.touch.remove_by_model,
        false => large && kind == SpotType::ContentAware,
    };
    let kit = by_model.then(|| app.model(Model::Fill)).flatten();
    app.edit_job_notes(ctx, label, move |doc| {
        let view = all.then(|| doc.clone());
        if removing {
            let onto = Onto {
                seen: view.as_ref(),
                ..Onto::default()
            };
            return remove(doc, id, &coverage, kit, onto);
        }
        let onto = Onto {
            mode,
            opacity: 1.0,
            seen: view.as_ref(),
        };
        match kit {
            Some(_) => take_out(doc, id, &coverage, (kit, Inpaint::spot(bounds)), onto),
            None => spot_heal(doc, id, &coverage, kind, onto).then(Vec::new),
        }
    });
}

/// From this many pixels across the Spot Healing Brush asks the model.
const LARGE: i32 = 48;

/// Takes out what is covered, by the model if there is one. Gives back what
/// there is to tell, or `None` if nothing changed.
pub(crate) fn remove(
    doc: &mut Document,
    id: LayerId,
    coverage: &Plane<u8>,
    kit: Option<Arc<Kit>>,
    onto: Onto,
) -> Option<Vec<String>> {
    take_out(doc, id, coverage, (kit, Inpaint::REMOVE), onto)
}

fn take_out(
    doc: &mut Document,
    id: LayerId,
    coverage: &Plane<u8>,
    (kit, how): (Option<Arc<Kit>>, Inpaint),
    onto: Onto,
) -> Option<Vec<String>> {
    let model = kit.map(ByModel::new);
    let how = Inpaint {
        by: model.as_ref().map(|m| m as &dyn Filler),
        ..how
    };
    let done = inpaint_onto(doc, id, coverage, &how, onto);
    let note = model.and_then(|m| m.problem());
    done.then(|| note.into_iter().collect())
}

pub fn pointer(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    let at = (p.x, p.y);
    match p.phase {
        Phase::Press => begin(app, p),
        Phase::Drag | Phase::Release => {
            let Some(mut stroke) = app.tools.stroke.take() else {
                return;
            };
            if let Some(tab) = app.tabs.get_mut(app.current) {
                stroke.line_to(&mut tab.doc, at);
            }
            if p.phase == Phase::Release {
                finish(app, ctx, stroke);
            } else {
                app.tools.stroke = Some(stroke);
            }
        }
    }
}

pub fn bar(app: &mut PhotogonApp, ui: &mut egui::Ui) {
    let tool = app.tools.current;
    if let Some(settings) = app.tools.options.touch.brush_mut(tool) {
        super::bar::brush(ui, settings, super::bar::Kind::Smear);
    }
    let model = tool == Tool::Remove && app.model(Model::Fill).is_some();
    let o = &mut app.tools.options.touch;
    if tool == Tool::SpotHeal {
        pick(ui, "Mode", &mut o.spot_mode, &HealMode::ALL);
        pick(ui, "Type", &mut o.spot_type, &SpotType::ALL);
        ui.checkbox(&mut o.spot_all_layers, "Sample All Layers");
    } else {
        ui.checkbox(&mut o.remove_all_layers, "Sample All Layers")
            .on_hover_text("Looks at every layer and paints the result onto the chosen one");
        ui.checkbox(&mut o.remove_each, "Remove after each stroke")
            .on_hover_text(crate::settings::keys(
                "Off: paint several strokes, Alt takes away, Enter removes them all",
            ));
        if model {
            ui.checkbox(&mut o.remove_by_model, "Use the Model")
                .on_hover_text("LaMa thinks up what was behind; off: pieces from around it");
        }
    }
    let by_model = model && o.remove_by_model;
    if super::marked::waits(app) {
        for (text, yes) in [("Remove", true), ("Clear", false)] {
            if ui.button(text).clicked() {
                super::marked::settle(app, &ui.ctx().clone(), yes);
            }
        }
    }
    crate::widgets::hint(
        ui,
        match tool {
            Tool::Remove if by_model => "Fills with what the model LaMa expects to be behind.",
            Tool::Remove => {
                "Basic: fills from what is around, by a classical method. No shadows or reflections."
            }
            _ => "Paint over a blemish. Texture comes from the area around it.",
        },
    );
}
