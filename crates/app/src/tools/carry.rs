//! Patch and Content-Aware Move: draw an outline with the lasso, then drag
//! what is inside it. A press inside the selection starts the drag; a press
//! anywhere else draws a new outline.

use egui::{Context, Painter, Ui, pos2};
use photogon_core::paint::{
    CloneSource, PatchHow, PatchMode, can_paint, content_move_with, patch_pattern, patch_with,
};
use photogon_core::select::outline;
use photogon_core::transform::shift_plane;
use photogon_core::{IRect, Plane};

use super::bar::pick;
use super::carry_view::Moving;
use super::selecting::clip_to_canvas;
use super::{Phase, Pointer, Tool};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CarryOptions {
    /// What Patch does with the dragged area.
    pub mode: PatchMode,
    /// Patch rebuilds the seam from the texture on both sides of it.
    pub content_aware: bool,
    /// Patch brings the detail only, not the background it stands on.
    pub transparent: bool,
    /// Content-Aware Move copies the content instead of moving it.
    pub extend: bool,
    /// Content-Aware looks at every visible layer.
    pub all_layers: bool,
}

impl CarryOptions {
    /// Content-Aware mends in place, so it has no Destination.
    fn patch(self) -> PatchHow {
        PatchHow {
            mode: if self.content_aware {
                PatchMode::Source
            } else {
                self.mode
            },
            content_aware: self.content_aware,
            transparent: self.transparent && !self.content_aware,
            all_layers: self.all_layers && self.content_aware,
        }
    }
}

/// An outlined area being dragged.
pub struct Carry {
    area: Plane<u8>,
    segments: Vec<[(i32, i32); 2]>,
    bounds: IRect,
    by: (i32, i32),
    /// The picture that moves along, or that shows through the area.
    pub shown: Moving,
}

/// Past this many edges the preview is just the box around the area.
const DETAILED: usize = 3000;

pub fn pointer(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    match p.phase {
        Phase::Press => press(app, ctx, p),
        _ if app.tools.carrying.is_some() => follow(app, ctx, p),
        _ => super::lasso::freehand(app, ctx, p),
    }
}

fn press(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    let inside = app
        .tab()
        .and_then(|t| t.doc.selection.as_ref())
        .filter(|s| s.get(p.x.floor() as i32, p.y.floor() as i32) >= 128 && !p.shift && !p.alt);
    if let Some(area) = inside {
        app.tools.carrying = Some(Carry {
            segments: outline(area),
            bounds: area.content_bounds(),
            area: area.clone(),
            by: (0, 0),
            shown: Moving::default(),
        });
    } else {
        super::lasso::freehand(app, ctx, p);
    }
}

/// Whether the area stays and takes on what lies where it is dragged to.
fn mends(app: &PhotogonApp) -> bool {
    let source = app.tools.options.carry.patch().mode == PatchMode::Source;
    app.tools.current == Tool::Patch && source
}

fn follow(app: &mut PhotogonApp, ctx: &Context, p: Pointer) {
    let (ax, ay) = app.tools.anchor;
    let by = ((p.x - ax).round() as i32, (p.y - ay).round() as i32);
    let mends = mends(app);
    if let (Some(mut carry), Some(tab)) = (app.tools.carrying.take(), app.tab()) {
        carry.by = by;
        let from = if mends { by } else { (0, 0) };
        carry.shown.look(ctx, &tab.doc, &carry.area, from);
        app.tools.carrying = Some(carry);
    }
    if p.phase != Phase::Release {
        return;
    }
    let Some(carry) = app.tools.carrying.take() else {
        return;
    };
    if by != (0, 0) {
        apply(app, ctx, carry.area, by);
    }
}

fn apply(app: &mut PhotogonApp, ctx: &Context, area: Plane<u8>, by: (i32, i32)) {
    let tool = app.tools.current;
    let how = app.tools.options.carry;
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let id = tab.doc.active.filter(|&id| can_paint(&tab.doc, id));
    let Some(id) = id.filter(|_| tab.mask_target().is_none() && !tab.proof.aids.quick_mask) else {
        app.notice(format!(
            "{} needs a visible pixel layer, not a mask.",
            tool.label()
        ));
        return;
    };
    // The selection follows the content, unless a patch only mended it.
    let follows = tool == Tool::ContentMove || how.patch().mode == PatchMode::Destination;
    app.edit_job(ctx, tool.step(), move |doc| {
        let done = match tool {
            Tool::ContentMove => content_move_with(doc, id, &area, by, how.extend, how.all_layers),
            _ => patch_with(doc, id, &area, by, how.patch(), 1.0),
        };
        if done && follows {
            doc.selection = Some(shift_plane(&area, by.0, by.1));
            clip_to_canvas(doc);
        }
        done
    });
}

/// The outline of the area at the place it would be dropped, and the picture
/// as it would be.
pub fn preview(app: &PhotogonApp, painter: &Painter, view: View) {
    let Some(carry) = &app.tools.carrying else {
        return;
    };
    let at = if mends(app) { (0, 0) } else { carry.by };
    carry.shown.draw(painter, view, carry.bounds, at);
    let (dx, dy) = (carry.by.0 as f32, carry.by.1 as f32);
    let at = |x: i32, y: i32| view.to_screen(pos2(x as f32 + dx, y as f32 + dy));
    if carry.segments.len() > DETAILED {
        let b = carry.bounds;
        let corners = [
            (b.x, b.y),
            (b.right(), b.y),
            (b.right(), b.bottom()),
            (b.x, b.bottom()),
        ];
        for i in 0..4 {
            let (from, to) = (corners[i], corners[(i + 1) % 4]);
            super::overlay::line(painter, at(from.0, from.1), at(to.0, to.1));
        }
        return;
    }
    for [from, to] in &carry.segments {
        super::overlay::line(painter, at(from.0, from.1), at(to.0, to.1));
    }
}

pub fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let options = &mut app.tools.options.carry;
    if app.tools.current == Tool::Patch {
        let kinds = [(false, "Normal"), (true, "Content-Aware")];
        pick(ui, "Patch", &mut options.content_aware, &kinds);
        if options.content_aware {
            crate::widgets::hint(
                ui,
                "Basic: the seam is rebuilt from the texture on both sides.",
            );
            ui.checkbox(&mut options.all_layers, "Sample All Layers");
            return;
        }
        for (mode, name) in [
            (PatchMode::Source, "Source"),
            (PatchMode::Destination, "Destination"),
        ] {
            ui.selectable_value(&mut options.mode, mode, name);
        }
        ui.checkbox(&mut options.transparent, "Transparent");
        ui.separator();
        use_pattern(app, ui);
        crate::widgets::hint(ui, "Outline an area, then drag it.");
    } else {
        ui.selectable_value(&mut options.extend, false, "Move");
        ui.selectable_value(&mut options.extend, true, "Extend");
        ui.checkbox(&mut options.all_layers, "Sample All Layers");
        crate::widgets::hint(
            ui,
            "Basic: the gap is filled classically, the edges are blended.",
        );
    }
}

/// Use Pattern: fills the outlined area with a pattern, matched to the tones
/// around it.
fn use_pattern(app: &mut PhotogonApp, ui: &mut Ui) {
    let ready = app.tab().is_some_and(|t| {
        t.doc.selection.is_some() && t.doc.active.is_some_and(|id| can_paint(&t.doc, id))
    });
    let button = ui.add_enabled(ready, egui::Button::new("Use Pattern"));
    super::pattern_bar::choose(app, ui);
    if !button.clicked() {
        return;
    }
    let o = &app.tools.options;
    let (transparent, scale) = (o.carry.transparent, o.pattern_scale);
    let Some(tile) = app.patterns.tile(&o.pattern) else {
        app.status = "Patch: choose a pattern that still exists.".into();
        return;
    };
    let ctx = ui.ctx().clone();
    app.edit_job(&ctx, "Patch Selection", move |doc| {
        let (Some(id), Some(area)) = (doc.active, doc.selection.clone()) else {
            return false;
        };
        let source = CloneSource::pattern(tile, scale, (0, 0));
        patch_pattern(doc, id, &area, &source, transparent)
    });
}
