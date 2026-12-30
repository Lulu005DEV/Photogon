//! History Brush and Art History Brush: paint an earlier state back in.

use egui::{ComboBox, DragValue, Ui};
use photogon_core::LayerId;
use photogon_core::paint::{
    ArtKind, ArtStroke, ArtStyle, CloneSource, Stroke, StrokeKit, StrokeMode, can_paint,
};

use super::bar::{Kind, brush, pick, portion};
use super::{Phase, Pointer, Tool};
use crate::app::PhotogonApp;
use crate::history_source::HistorySource;
use crate::session::Tab;

/// The layer as it was in the state chosen as the source, or why there is
/// none.
pub(super) fn source(tab: &mut Tab, id: LayerId) -> Result<CloneSource, String> {
    tab.source_copy()
        .and_then(|doc| CloneSource::layer(&doc, id, (0, 0)))
        .ok_or_else(|| {
            let name = tab.source_name();
            format!("This layer is not in the source ({name}).")
        })
}

pub fn pointer(app: &mut PhotogonApp, p: Pointer) {
    let tool = app.tools.current;
    let label = tool.label();
    let o = &app.tools.options.history;
    let art = tool == Tool::ArtHistoryBrush;
    let settings = if art { o.art_brush } else { o.brush };
    let style = ArtStyle {
        kind: o.art_style,
        area: o.art_area,
        tolerance: o.art_tolerance,
    };
    let at = (p.x, p.y);
    let pen = p.held(&settings);
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    match p.phase {
        Phase::Press => {
            if tab.mask_target().is_some() || tab.proof.aids.quick_mask {
                app.notice(format!("{label} works on pixels, not on masks."));
                return;
            }
            let Some(id) = tab.doc.active.filter(|&id| can_paint(&tab.doc, id)) else {
                app.cannot_paint(label);
                return;
            };
            let from = match source(tab, id) {
                Ok(from) => from,
                Err(why) => {
                    app.status = why;
                    return;
                }
            };
            tab.finish_gesture();
            tab.begin_gesture(tool.step());
            app.tools.seed = app.tools.seed.wrapping_add(1);
            let settings = photogon_core::paint::BrushSettings {
                seed: app.tools.seed,
                ..settings
            };
            let kit = StrokeKit {
                images: app.tools.images.clone(),
                pen: Some(pen),
                zoom: tab.view.scale(),
                ..StrokeKit::default()
            };
            if art {
                let doc = &mut tab.doc;
                app.tools.art = ArtStroke::begin(doc, id, settings, kit, (from, style), at);
            } else {
                let mode = StrokeMode::Restore(Box::new(from));
                let doc = &mut tab.doc;
                app.tools.stroke = Stroke::begin_with(doc, id, mode, settings, kit, at);
            }
        }
        Phase::Drag | Phase::Release => {
            if let Some(stroke) = &mut app.tools.stroke {
                stroke.line_to_with(&mut tab.doc, at, pen);
            }
            if let Some(stroke) = &mut app.tools.art {
                stroke.line_to(&mut tab.doc, at, pen);
            }
            if p.phase == Phase::Release {
                if let Some(mut stroke) = app.tools.stroke.take() {
                    stroke.finish(&mut tab.doc);
                }
                app.tools.art = None;
                tab.finish_gesture();
            }
        }
    }
}

pub fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let art = app.tools.current == Tool::ArtHistoryBrush;
    if let Some(tab) = app.tabs.get_mut(app.current) {
        let shown = tab.source_name();
        let label = ui.label("Source");
        ComboBox::from_id_salt("history-source")
            .selected_text(shown.clone())
            .show_ui(ui, |ui| {
                let opened = &mut tab.history_source;
                ui.selectable_value(opened, HistorySource::Opened, "Opened state");
                for (i, snapshot) in tab.snapshots.iter().enumerate() {
                    ui.selectable_value(opened, HistorySource::Snapshot(i), &snapshot.name);
                }
                if let HistorySource::Step(n) = *opened {
                    ui.selectable_value(opened, HistorySource::Step(n), &shown);
                }
            })
            .response
            .labelled_by(label.id);
    }
    let o = &mut app.tools.options.history;
    if art {
        brush(ui, &mut o.art_brush, Kind::Copy);
        pick(ui, "Style", &mut o.art_style, &ArtKind::ALL);
        let label = ui.label("Area");
        let area = DragValue::new(&mut o.art_area).range(2.0..=500.0);
        ui.add(area.suffix(" px")).labelled_by(label.id);
        portion(ui, "Tolerance", &mut o.art_tolerance);
    } else {
        brush(ui, &mut o.brush, Kind::Copy);
        crate::widgets::hint(
            ui,
            "Basic: paints from the opened state, a snapshot or a step chosen in History.",
        );
    }
}
