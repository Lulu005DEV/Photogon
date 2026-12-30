//! The strip of frames: a small picture, a number and a time for each.

use egui::{
    Align2, FontId, Rect, Role, ScrollArea, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use super::State;
use crate::session::Tab;
use crate::theme;

const CELL: f32 = 76.0;
const PICTURE: (u32, u32) = (64, 48);
const HEIGHT: f32 = 80.0;

/// A frame time as people say it: 0.1 s, 1 s, 2.5 s.
pub fn seconds(ms: u32) -> String {
    let text = format!("{:.2}", f64::from(ms) / 1000.0);
    format!("{} s", text.trim_end_matches('0').trim_end_matches('.'))
}

pub fn show(ui: &mut Ui, tab: &mut Tab, state: &mut State) {
    let count = tab.doc.extras.timeline.frames.len();
    let hs = tab.history.state();
    let selected = state.selected;
    let scroll_to = std::mem::take(&mut state.scroll_to);
    let mut clicked = None;
    ScrollArea::horizontal()
        .id_salt("timeline-strip")
        .auto_shrink([false, true])
        .show_viewport(ui, |ui, view| {
            let (all, _) =
                ui.allocate_exact_size(vec2(count as f32 * CELL, HEIGHT), Sense::hover());
            let first = (view.min.x / CELL).floor().max(0.0) as usize;
            let last = ((view.max.x / CELL).ceil().max(0.0) as usize + 1).min(count);
            for i in first..last {
                let rect = Rect::from_min_size(
                    all.min + vec2(i as f32 * CELL, 0.0),
                    vec2(CELL - 4.0, HEIGHT),
                );
                let id = ui.scope_id().with(("animation frame", i));
                let response = ui.interact(rect, id, Sense::click());
                response.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, format!("Animation frame {}", i + 1))
                });
                if response.clicked() {
                    clicked = Some(i);
                }
                let time = tab.doc.extras.timeline.frames[i].delay_ms;
                let picture = state.thumbs.get(ui.ctx(), &tab.doc, hs, i, PICTURE);
                let painter = ui.painter_at(rect);
                let fill = if response.hovered() {
                    theme::hover()
                } else {
                    theme::raised()
                };
                painter.rect_filled(rect, 3.0, fill);
                if let Some(t) = picture {
                    let size = t.resolution_vec2();
                    let at = Rect::from_center_size(
                        pos2(rect.center().x, rect.top() + 4.0 + PICTURE.1 as f32 / 2.0),
                        size,
                    );
                    painter.image(
                        t.id(),
                        at,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
                let text = format!("{}  {}", i + 1, seconds(time));
                painter.text(
                    pos2(rect.center().x, rect.bottom() - 3.0),
                    Align2::CENTER_BOTTOM,
                    text,
                    FontId::proportional(11.0),
                    theme::text(),
                );
                if i == selected {
                    painter.rect_stroke(
                        rect,
                        3.0,
                        Stroke::new(2.0, theme::accent()),
                        StrokeKind::Inside,
                    );
                }
            }
            if scroll_to {
                let mine = Rect::from_min_size(
                    all.min + vec2(selected as f32 * CELL, 0.0),
                    vec2(CELL, HEIGHT),
                );
                ui.scroll_to_rect(mine, None);
            }
        });
    if state.thumbs.busy(hs) {
        ui.ctx().request_repaint();
    }
    if let Some(i) = clicked {
        state.selected = i;
        state.play = None;
        tab.edit("Show Frame", |doc| doc.show_frame(i));
    }
}

#[cfg(test)]
mod tests {
    use super::seconds;

    #[test]
    fn times_are_said_the_short_way() {
        assert_eq!(seconds(100), "0.1 s");
        assert_eq!(seconds(1000), "1 s");
        assert_eq!(seconds(2500), "2.5 s");
        assert_eq!(seconds(40), "0.04 s");
        assert_eq!(seconds(60_000), "60 s");
    }
}
