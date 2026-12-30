//! A message over the canvas for something that could not be done, so that it
//! is seen where the person is looking. The status bar shows it too.

use egui::{Align2, Color32, FontId, Rect, Stroke, StrokeKind, Ui, pos2, vec2};
use photogon_core::{Document, LayerId, LayerKind};

use crate::app::PhotogonApp;
use crate::theme;

/// How long it stays, in seconds.
const STAYS: f64 = 4.0;

#[derive(Default)]
pub struct Notice {
    text: String,
    /// When it was first drawn.
    since: Option<f64>,
}

impl Notice {
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl PhotogonApp {
    pub fn notice(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.status.clone_from(&text);
        self.notice = Notice { text, since: None };
    }

    /// Says why a tool cannot change the active layer.
    pub fn cannot_paint(&mut self, tool: &str) {
        let why = self.tab().map_or("no picture is open", |t| {
            t.doc
                .active
                .map_or("no layer is chosen", |id| obstacle(&t.doc, id))
        });
        self.notice(format!("Could not use the {tool} because {why}."));
    }
}

/// What keeps a layer from being painted on.
fn obstacle(doc: &Document, id: LayerId) -> &'static str {
    let Some(layer) = doc.layer(id) else {
        return "no layer is chosen";
    };
    if !layer.props.visible {
        return "the layer is hidden";
    }
    if !doc.is_shown(id) {
        return "the layer is in a hidden group";
    }
    match &layer.props.kind {
        LayerKind::Group { .. } => "a group has no pixels of its own",
        LayerKind::Adjustment(_) => "an adjustment layer has no pixels",
        LayerKind::Fill(_) => "a fill layer has no pixels of its own",
        LayerKind::Text(_) => "the layer is text. Rasterize it first",
        LayerKind::Shape(_) => "the layer is a shape. Rasterize it first",
        LayerKind::Smart(_) => "the layer is a smart object. Rasterize it or edit its contents",
        LayerKind::Raster if layer.props.locks.pixels => "the layer is locked",
        LayerKind::Raster => "there is nothing to change here",
    }
}

pub fn draw(app: &mut PhotogonApp, ui: &Ui, area: Rect) {
    let n = &mut app.notice;
    if n.text.is_empty() {
        return;
    }
    let now = ui.input(|i| i.time);
    let since = *n.since.get_or_insert(now);
    let age = now - since;
    if age > STAYS {
        n.text.clear();
        return;
    }
    let wait = std::time::Duration::from_secs_f64(STAYS - age + 0.02);
    ui.ctx().request_repaint_after(wait);
    let painter = ui.painter_at(area);
    let width = (area.width() - 60.0).clamp(120.0, 460.0);
    let font = FontId::proportional(14.0);
    let words = painter.layout(n.text.clone(), font, theme::text(), width);
    let size = words.size() + vec2(28.0, 18.0);
    let middle = pos2(area.center().x, area.top() + 24.0 + size.y / 2.0);
    let panel = Rect::from_center_size(middle, size);
    painter.rect_filled(panel, 6.0, theme::panel());
    let edge = Stroke::new(1.0, theme::mark());
    painter.rect_stroke(panel, 6.0, edge, StrokeKind::Inside);
    let at = Align2::CENTER_CENTER.align_size_within_rect(words.size(), panel);
    painter.galley(at.min, words, Color32::WHITE);
}
