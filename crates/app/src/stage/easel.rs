//! The picture in the middle of a window: how it lies, moving and zooming,
//! and what the pointer does on it.

use egui::{Painter, Pos2, Rect, Response, Sense, Ui, pos2};

use crate::canvas::navigate;
use crate::canvas::view::View;
use crate::settings::view::ViewPrefs;
use crate::theme;
use crate::tools::Tool;
use crate::tools::input::{self, Phase, Pointer};

pub struct Easel {
    pub view: View,
    /// All of the picture is kept in view.
    pub fitted: bool,
    laid_out: (f32, f32),
    pub pressed: bool,
}

/// One frame of it.
pub struct Shown {
    pub painter: Painter,
    pub view: View,
    /// The pointer, while it is over the picture and does not move it.
    pub over: Option<Pos2>,
    /// What it did, in pixels of the picture.
    pub pointers: Vec<Pointer>,
    pub response: Response,
}

impl Default for Easel {
    fn default() -> Self {
        Self {
            view: View::new(100, 100),
            fitted: true,
            laid_out: (0.0, 0.0),
            pressed: false,
        }
    }
}

impl Easel {
    pub fn fit(&mut self) {
        let (w, h) = self.laid_out;
        self.view.fit(w.max(1.0) as u32, h.max(1.0) as u32);
        self.view.center = pos2(w / 2.0, h / 2.0);
        self.fitted = true;
    }

    pub fn zoom_to(&mut self, zoom: f32) {
        let middle = self.view.area.center();
        self.view.zoom_at(middle, zoom);
        self.fitted = false;
    }

    /// Takes up what is left of `ui`. `tool` is Hand or Zoom for those, and
    /// anything else for a tool of the window's own.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        prefs: &ViewPrefs,
        size: (f32, f32),
        tool: Tool,
        name: &str,
    ) -> Shown {
        let area = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(area, Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, name));
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0.0, theme::surround());
        let moved = self.view.area.size() != area.size() || self.laid_out != size;
        self.view.area = area;
        self.view.pixels_per_point = ui.ctx().pixels_per_point();
        self.laid_out = size;
        if self.fitted && moved {
            self.fit();
        }
        let was = (self.view.zoom, self.view.center);
        let whole = (size.0 as u32, size.1 as u32);
        let how = (prefs, self.pressed, false);
        navigate::apply(ui, &response, &mut self.view, tool, whole, how, true);
        if (self.view.zoom, self.view.center) != was {
            self.fitted = false;
        }
        let view = self.view;
        let busy = navigate::is_panning(ui, tool, self.pressed) || tool == Tool::Zoom;
        let mut out = Shown {
            painter,
            view,
            over: response.hover_pos().filter(|_| !busy),
            pointers: Vec::new(),
            response,
        };
        if !busy {
            out.pointers = input::collect(ui, &out.response, view, self.pressed);
            if let Some(last) = out.pointers.last() {
                self.pressed = last.phase != Phase::Release;
            }
        }
        out
    }
}

impl Shown {
    /// A rectangle of the picture on the screen.
    pub fn on_screen(&self, r: Rect) -> Rect {
        Rect::from_two_pos(self.view.to_screen(r.min), self.view.to_screen(r.max))
    }
}
