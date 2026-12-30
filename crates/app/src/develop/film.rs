//! The filmstrip below the picture when several raw files are open.

use egui::{Color32, FontId, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::session::Session;
use crate::theme;

pub(super) fn show(s: &mut Session, ui: &mut Ui) {
    let mut go = None;
    let held = ui.input(|i| i.modifiers);
    ScrollArea::horizontal()
        .id_salt("camera-raw-film")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for i in 0..s.photos.len() {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(116.0, 92.0), Sense::click());
                    let p = &s.photos[i];
                    let on = i == s.at;
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Button, true, on, &p.name)
                    });
                    let paint = ui.painter_at(rect.expand(1.0));
                    let fill = if on || p.chosen {
                        theme::hover()
                    } else {
                        theme::raised()
                    };
                    paint.rect_filled(rect, 3.0, fill);
                    let room = Rect::from_min_size(rect.min, vec2(116.0, 74.0)).shrink(4.0);
                    match (&p.thumb, &p.source) {
                        (Some(t), _) => {
                            let size = t.resolution_vec2();
                            let by = (room.width() / size.x).min(room.height() / size.y);
                            let r = Rect::from_center_size(room.center(), size * by);
                            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                            paint.image(t.id(), r, uv, Color32::WHITE);
                        }
                        (None, why) => {
                            let text = if why.is_err() {
                                "Not readable"
                            } else {
                                "Reading…"
                            };
                            let font = FontId::proportional(10.5);
                            let middle = egui::Align2::CENTER_CENTER;
                            paint.text(room.center(), middle, text, font, theme::text_dim());
                        }
                    }
                    let font = FontId::proportional(10.5);
                    let mark = if p.touched() { "• " } else { "" };
                    let name = format!("{mark}{}", p.name);
                    let words = paint.layout(name, font, theme::text(), 108.0);
                    let at = rect.left_bottom() + vec2(4.0, -16.0);
                    paint.with_clip_rect(rect).galley(at, words, theme::text());
                    let edge = if on { theme::accent() } else { theme::border() };
                    let edge = Stroke::new(if on { 2.0 } else { 1.0 }, edge);
                    paint.rect_stroke(rect, 3.0, edge, StrokeKind::Inside);
                    if response.clicked() {
                        if held.command {
                            s.photos[i].chosen = !s.photos[i].chosen;
                            let at = s.at;
                            s.photos[at].chosen = true;
                        } else if held.shift {
                            let (a, b) = (s.at.min(i), s.at.max(i));
                            s.photos[a..=b].iter_mut().for_each(|p| p.chosen = true);
                        } else {
                            s.photos.iter_mut().for_each(|p| p.chosen = false);
                            go = Some(i);
                        }
                    }
                }
            });
            ui.add_space(2.0);
        });
    if let Some(i) = go {
        s.go(i);
    }
}

impl Session {
    /// Gives the chosen pictures the settings of the one in front, except for
    /// what is about that picture alone.
    pub(super) fn sync(&mut self) {
        let now = self.photo().now.clone();
        for i in self.taken() {
            if i != self.at {
                let d = &self.photos[i].now;
                self.photos[i].now = photogon_core::develop::presets::over(&now, d);
                self.photos[i].settle();
                self.photos[i].thumb = None;
            }
        }
    }
}
