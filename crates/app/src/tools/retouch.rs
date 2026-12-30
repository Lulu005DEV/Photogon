//! Clone Stamp and Healing Brush. Alt-click chooses where to copy from.

use egui::Context;
use photogon_core::blend::BlendMode;
use photogon_core::paint::{
    BrushSettings, CloneSource, Onto, Scope, Stroke, StrokeKit, StrokeMode, can_paint, heal_onto,
};
use photogon_core::{Document, LayerId};

use super::{Phase, Pointer, Tool, Tools};
use crate::app::PhotogonApp;

/// Where a brush at `at` copies from, and where its copy is anchored. An
/// aligned brush keeps the distance and anchor of the first stroke.
pub(super) fn plan(tools: &Tools, at: (f32, f32)) -> Option<((i32, i32), (f32, f32))> {
    let source = tools.sources.current()?;
    match tools.clone_offset {
        Some(kept) if tools.options.clone_aligned => Some((kept, tools.clone_anchor)),
        _ => {
            let offset = (
                (source.at.0 - at.0).round() as i32,
                (source.at.1 - at.1).round() as i32,
            );
            Some((offset, at))
        }
    }
}

/// Like `plan`, and remembers it for the next stroke.
fn offset(app: &mut PhotogonApp, at: (f32, f32)) -> Option<((i32, i32), (f32, f32))> {
    let (offset, anchor) = plan(&app.tools, at)?;
    app.tools.clone_offset = Some(offset);
    app.tools.clone_anchor = anchor;
    Some((offset, anchor))
}

fn begin(app: &mut PhotogonApp, p: Pointer) {
    let at = (p.x, p.y);
    let Some((offset, anchor)) = offset(app, at) else {
        app.status = crate::settings::keys("Alt-click to choose where to copy from.");
        return;
    };
    let healing = app.tools.current == Tool::Heal;
    let o = &app.tools.options;
    let scope = o.clone_scope;
    let brush = if healing {
        // What shows while healing is a plain copy; the mode comes at the end.
        BrushSettings {
            blend: BlendMode::Normal,
            ..o.heal
        }
    } else {
        o.stamp
    };
    let warp = app.tools.sources.current().map(|slot| slot.warp(anchor));
    let label = app.tools.current.step();
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let paintable = tab.doc.active.filter(|&id| can_paint(&tab.doc, id));
    let (Some(id), None) = (paintable, tab.mask_target()) else {
        app.cannot_paint("tool");
        return;
    };
    let Some(source) = copy_from(&tab.doc, id, scope, offset) else {
        return;
    };
    let source = match warp {
        Some(warp) => source.warped(warp),
        None => source,
    };
    tab.finish_gesture();
    tab.begin_gesture(label);
    let mode = StrokeMode::Clone(Box::new(source));
    let kit = StrokeKit {
        images: app.tools.images.clone(),
        pen: Some(p.held(&brush)),
        zoom: tab.view.scale(),
        ..StrokeKit::default()
    };
    app.tools.stroke = Stroke::begin_with(&mut tab.doc, id, mode, brush, kit, at);
}

/// What a brush that copies from `offset` pixels away sees.
pub(super) fn copy_from(
    doc: &Document,
    id: LayerId,
    scope: Scope,
    offset: (i32, i32),
) -> Option<CloneSource> {
    match scope.picture(doc, id) {
        Some(view) => Some(CloneSource::image(&view, offset)),
        None => CloneSource::layer(doc, id, offset),
    }
}

/// The healing brush shows a plain copy while dragging; releasing blends it
/// into its surroundings in the background.
fn finish(app: &mut PhotogonApp, ctx: &Context, mut stroke: Stroke) {
    let healing = app.tools.current == Tool::Heal;
    let o = &app.tools.options;
    let (opacity, mode, scope) = (o.heal.opacity, o.heal_mode, o.clone_scope);
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    stroke.finish(&mut tab.doc);
    if !healing {
        tab.finish_gesture();
        return;
    }
    tab.cancel_gesture();
    let StrokeMode::Clone(source) = stroke.mode().clone() else {
        return;
    };
    let (id, coverage) = (stroke.layer(), stroke.coverage().clone());
    app.edit_job(ctx, "Healing Brush", move |doc| {
        let view = scope.picture(doc, id);
        let onto = Onto {
            mode,
            opacity,
            seen: view.as_ref(),
        };
        heal_onto(doc, id, &coverage, &source, onto, false)
    });
}

pub fn pointer(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    let at = (p.x, p.y);
    if p.alt && app.tools.stroke.is_none() {
        if p.phase == Phase::Press {
            app.tools.sources.set(at);
            app.tools.clone_offset = None;
            app.status = "Source set.".into();
        }
        return;
    }
    match p.phase {
        Phase::Press => begin(app, p),
        Phase::Drag | Phase::Release => {
            let Some(mut stroke) = app.tools.stroke.take() else {
                return;
            };
            let brush = app.tools.brush_at(1.0).unwrap_or_default();
            if let Some(tab) = app.tabs.get_mut(app.current) {
                stroke.line_to_with(&mut tab.doc, at, p.held(&brush));
            }
            if p.phase == Phase::Release {
                finish(app, ctx, stroke);
            } else {
                app.tools.stroke = Some(stroke);
            }
        }
    }
}
