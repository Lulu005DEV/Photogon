//! Brush and eraser.

use photogon_core::automate::{Edit, Step};
use photogon_core::paint::mask::can_paint_mask;
use photogon_core::paint::{BrushSettings, CloneSource, Stroke, StrokeKit, StrokeMode, can_paint};
use photogon_core::{LayerId, Rgba8};

use super::tracing::traced;
use super::{Phase, Pointer, Tool, luma};
use crate::app::PhotogonApp;
use crate::session::Tab;

impl super::Tools {
    /// The brush settings the current tool paints with, if it paints.
    pub fn brush_mut(&mut self) -> Option<&mut BrushSettings> {
        match self.current {
            Tool::Brush => Some(&mut self.options.brush),
            Tool::Pencil => Some(&mut self.options.pencil),
            Tool::Eraser => Some(&mut self.options.eraser),
            Tool::Stamp => Some(&mut self.options.stamp),
            Tool::Heal => Some(&mut self.options.heal),
            Tool::PatternStamp => Some(&mut self.options.pattern_brush),
            Tool::BackgroundEraser => Some(&mut self.options.erasers.background),
            Tool::ColorReplace => Some(&mut self.options.erasers.replace),
            Tool::HistoryBrush => Some(&mut self.options.history.brush),
            Tool::ArtHistoryBrush => Some(&mut self.options.history.art_brush),
            tool => self.options.touch.brush_mut(tool),
        }
    }

    /// The brush the current tool puts down at `scale` screen pixels to a
    /// picture pixel.
    pub fn brush_at(&self, scale: f32) -> Option<BrushSettings> {
        let o = &self.options;
        Some(match self.current {
            Tool::Brush => o.brush,
            Tool::Pencil => o.pencil,
            Tool::Eraser => o.erasers.mode.brush(o.eraser, scale),
            Tool::Stamp => o.stamp,
            Tool::Heal => o.heal,
            Tool::PatternStamp => o.pattern_brush,
            Tool::BackgroundEraser => o.erasers.background,
            Tool::ColorReplace => o.erasers.replace,
            Tool::HistoryBrush => o.history.brush,
            Tool::ArtHistoryBrush => o.history.art_brush,
            tool => o.touch.brush(tool)?,
        })
    }
}

pub fn pointer(app: &mut PhotogonApp, p: Pointer) {
    let mut daubs = None;
    let current = app.tools.current;
    let (mode, label, brush) = match current {
        Tool::Eraser => {
            let scale = app.tab().map_or(1.0, |t| t.view.scale());
            let brush = app.tools.brush_at(scale).unwrap_or_default();
            (StrokeMode::Erase, "Eraser", brush)
        }
        Tool::Pencil => (
            StrokeMode::Paint(app.foreground),
            "Pencil",
            app.tools.options.pencil,
        ),
        Tool::PatternStamp => {
            let Some(source) = pattern_source(app, p) else {
                app.status = "Pattern Stamp: choose a pattern that still exists.".into();
                return;
            };
            let mode = if app.tools.options.pattern_impressionist {
                daubs = Some(Box::new(source));
                StrokeMode::Paint(app.foreground)
            } else {
                StrokeMode::Clone(Box::new(source))
            };
            (mode, "Pattern Stamp", app.tools.options.pattern_brush)
        }
        Tool::BackgroundEraser => (
            StrokeMode::Erase,
            "Background Eraser",
            app.tools.options.erasers.background,
        ),
        Tool::ColorReplace => (
            StrokeMode::Paint(app.foreground),
            "Color Replacement",
            BrushSettings {
                blend: app.tools.options.erasers.replace_mode,
                aliased: !app.tools.options.erasers.replace_anti_alias,
                ..app.tools.options.erasers.replace
            },
        ),
        _ => (
            StrokeMode::Paint(app.foreground),
            "Brush",
            app.tools.options.brush,
        ),
    };
    let (tool, mode, label) = match current {
        Tool::Brush | Tool::Pencil if app.tools.erasing => {
            (Tool::Eraser, StrokeMode::Erase, "Eraser")
        }
        _ => (current, mode, label),
    };
    let similar = super::erasers::limit(app);
    let to_history = app.tools.options.erasers.to_history && current == Tool::Eraser;
    let pen = p.held(&brush);
    let pressure = pen.pressure;
    // On a mask the brush paints with the foreground's brightness and the
    // eraser with the background's.
    let on_mask = match tool {
        Tool::Eraser => luma(app.background),
        _ => luma(app.foreground),
    };
    let paper = app.background;
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    let at = (p.x, p.y);
    match p.phase {
        Phase::Press => {
            let quick = tab.proof.aids.quick_mask;
            if similar.is_some() && (quick || tab.mask_target().is_some()) {
                app.notice(format!("{label} works on pixels, not on masks."));
                return;
            }
            let (target, mode) = match tab.mask_target() {
                // Quick Mask paints the selection itself. Black adds to
                // whichever area the options say the color marks.
                _ if quick => {
                    let marks_selected = tab.proof.aids.quick_look.selected;
                    let value = if marks_selected {
                        255 - on_mask
                    } else {
                        on_mask
                    };
                    (tab.doc.active, StrokeMode::Selection(value))
                }
                Some(id) => (
                    Some(id).filter(|&id| can_paint_mask(&tab.doc, id)),
                    StrokeMode::Mask(on_mask),
                ),
                None => (tab.doc.active.filter(|&id| can_paint(&tab.doc, id)), mode),
            };
            let Some(id) = target else {
                app.cannot_paint(label);
                return;
            };
            let from = (to_history && matches!(mode, StrokeMode::Erase))
                .then(|| super::history_brush::source(tab, id));
            let mode = match from {
                None => mode,
                Some(Ok(source)) => StrokeMode::Restore(Box::new(source)),
                Some(Err(why)) => {
                    app.status = why;
                    return;
                }
            };
            tab.finish_gesture();
            tab.begin_gesture(tool.step());
            let mode = on_background(tab, id, tool, mode, paper);
            let from = app.tools.last_stroke_end.filter(|_| p.shift).unwrap_or(at);
            // A new seed each stroke, so jitter differs from stroke to stroke.
            app.tools.seed = app.tools.seed.wrapping_add(1);
            let brush = BrushSettings {
                seed: app.tools.seed,
                ..brush
            };
            let kit = StrokeKit {
                images: app.tools.images.clone(),
                background: app.background,
                pen: Some(pen),
                zoom: tab.view.scale(),
                wear: app.tools.wear,
                similar,
                daubs,
                ..StrokeKit::default()
            };
            let recorded = app.workspace.automation.recording.is_some()
                && matches!(tool, Tool::Brush | Tool::Pencil | Tool::Eraser);
            let ink = match &mode {
                _ if !recorded => None,
                StrokeMode::Paint(c) if tool != Tool::Eraser => Some(Some(*c)),
                StrokeMode::Paint(_) | StrokeMode::Erase => Some(None),
                _ => None,
            };
            let kept = ink.map(|c| traced(label, c, &brush, &kit, from, pressure));
            app.tools.traced = kept;
            app.tools.stroke = Stroke::begin_with(&mut tab.doc, id, mode, brush, kit, from);
            if let Some(stroke) = &mut app.tools.stroke {
                stroke.line_to_with(&mut tab.doc, at, pen);
            }
            app.tools.trace(at, pressure);
        }
        Phase::Drag => {
            if let Some(stroke) = &mut app.tools.stroke {
                stroke.line_to_with(&mut tab.doc, at, pen);
            }
            app.tools.trace(at, pressure);
        }
        Phase::Release => {
            if let Some(mut stroke) = app.tools.stroke.take() {
                stroke.line_to_with(&mut tab.doc, at, pen);
                stroke.finish(&mut tab.doc);
                app.tools.wear = stroke.wear();
                app.tools.last_stroke_end = Some(at);
                app.tools.trace(at, pressure);
                if let Some(stroke) = app.tools.traced.take() {
                    app.record(Step::Edit(Box::new(Edit::Paint(Box::new(stroke)))));
                }
                if let Some(tab) = app.tab_mut() {
                    tab.finish_gesture();
                }
            }
        }
    }
}

/// On the Background, the Eraser paints the background colour, as in
/// Photoshop; the Background Eraser first makes it an ordinary "Layer 0"
/// (inside the stroke's undo step).
fn on_background(
    tab: &mut Tab,
    id: LayerId,
    tool: Tool,
    mode: StrokeMode,
    paper: Rgba8,
) -> StrokeMode {
    if !tab.doc.is_background(id) || !matches!(mode, StrokeMode::Erase) {
        return mode;
    }
    if tool == Tool::Eraser {
        return StrokeMode::Paint(paper);
    }
    tab.doc.layer_from_background("Layer 0");
    mode
}

/// The pattern the stamp paints with. Unless it is aligned, the pattern
/// starts again at the point where the stroke begins.
fn pattern_source(app: &PhotogonApp, p: Pointer) -> Option<CloneSource> {
    let o = &app.tools.options;
    let tile = app.patterns.tile(&o.pattern)?;
    let phase = if o.pattern_aligned {
        (0, 0)
    } else {
        (p.x.floor() as i32, p.y.floor() as i32)
    };
    Some(CloneSource::pattern(tile, o.pattern_scale, phase))
}
