//! A panel whose list takes all the height that its buttons leave, so that
//! making the panel taller shows more rows.

use egui::{Id, Ui};

/// The lowest a list gets before the whole panel scrolls instead.
const LOWEST: f32 = 40.0;

pub struct Fill {
    id: Id,
    top: f32,
    /// The height for the list this time.
    pub list: f32,
}

impl Fill {
    /// Call before anything in the panel is drawn. `room` is the height the
    /// whole panel has. What the rest of the panel needs is remembered from
    /// the last frame.
    pub fn start(ui: &Ui, name: &str, room: f32) -> Self {
        let id = Id::NULL.with(name);
        let rest: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(120.0);
        Self {
            id,
            top: ui.cursor().top(),
            list: (room - rest).max(LOWEST),
        }
    }

    /// Call after everything is drawn.
    pub fn finish(self, ui: &Ui) {
        let rest = ui.cursor().top() - self.top - self.list;
        let was: Option<f32> = ui.data(|d| d.get_temp(self.id));
        if was.is_none_or(|w| (w - rest).abs() > 0.5) {
            ui.data_mut(|d| d.insert_temp(self.id, rest));
            ui.ctx().request_repaint();
        }
    }
}
