//! Scroll bars along the bottom and the right of the canvas, shown while
//! part of the picture is out of view.

use egui::{Color32, Rect, Sense, Ui, pos2, vec2};

use super::view::View;

const WIDE: f32 = 11.0;
/// The shortest a bar gets, in screen points.
const LEAST: f32 = 28.0;

/// Where the bar stands for a side `size` long of which `from..to` is on
/// screen: its start and end as parts of the track. `None` if all of it is.
fn span(size: f32, from: f32, to: f32) -> Option<(f32, f32)> {
    if from <= 0.5 && to >= size - 0.5 {
        return None;
    }
    // The track is as long as the picture and whatever is seen beside it.
    let (low, high) = (from.min(0.0), to.max(size));
    let all = (high - low).max(1.0);
    Some(((from - low) / all, (to - low) / all))
}

/// Draws the bars and moves the view with them. True while one is held.
pub fn show(ui: &Ui, view: &mut View, (width, height): (u32, u32), area: Rect) -> bool {
    if view.angle != 0.0 || view.flip || area.width() < 80.0 || area.height() < 80.0 {
        return false;
    }
    let seen = area.size() / view.scale();
    let mut held = false;
    for across in [true, false] {
        let (size, middle, room) = if across {
            (width as f32, view.center.x, seen.x)
        } else {
            (height as f32, view.center.y, seen.y)
        };
        let (from, to) = (middle - room / 2.0, middle + room / 2.0);
        let Some((start, end)) = span(size, from, to) else {
            continue;
        };
        let track = if across {
            Rect::from_min_max(
                pos2(area.left(), area.bottom() - WIDE),
                area.max - vec2(WIDE, 0.0),
            )
        } else {
            Rect::from_min_max(
                pos2(area.right() - WIDE, area.top()),
                area.max - vec2(0.0, WIDE),
            )
        };
        let long = if across {
            track.width()
        } else {
            track.height()
        };
        let (mut a, mut b) = (start * long, end * long);
        if b - a < LEAST {
            let mid = ((a + b) / 2.0).clamp(LEAST / 2.0, long - LEAST / 2.0);
            (a, b) = (mid - LEAST / 2.0, mid + LEAST / 2.0);
        }
        let bar = if across {
            Rect::from_min_max(
                pos2(track.left() + a, track.top() + 2.0),
                pos2(track.left() + b, track.bottom() - 2.0),
            )
        } else {
            Rect::from_min_max(
                pos2(track.left() + 2.0, track.top() + a),
                pos2(track.right() - 2.0, track.top() + b),
            )
        };
        let name = if across {
            "Horizontal scroll bar"
        } else {
            "Vertical scroll bar"
        };
        let id = ui.scope_id().with(name);
        let response = ui.interact(track, id, Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ScrollBar, true, name));
        let all = (to.max(size) - from.min(0.0)).max(1.0);
        let pull = response.drag_delta();
        let mut by = if across { pull.x } else { pull.y } / long * all;
        // A click beside the bar goes on by a window's length.
        if let Some(p) = response.interact_pointer_pos()
            && response.clicked()
            && !bar.contains(p)
        {
            let before = if across {
                p.x < bar.left()
            } else {
                p.y < bar.top()
            };
            by = if before { -room } else { room } * 0.9;
        }
        if across {
            view.center.x += by;
        } else {
            view.center.y += by;
        }
        held |= response.is_pointer_button_down_on();
        let light = if response.hovered() || response.dragged() {
            150
        } else {
            90
        };
        let paint = ui.painter_at(area);
        paint.rect_filled(track, 0.0, Color32::from_black_alpha(70));
        paint.rect_filled(bar, 3.5, Color32::from_white_alpha(light));
    }
    held
}

#[cfg(test)]
mod tests {
    use super::span;

    #[test]
    fn a_bar_shows_only_while_something_is_out_of_view() {
        assert_eq!(span(100.0, -20.0, 120.0), None);
        assert_eq!(span(100.0, 25.0, 75.0), Some((0.25, 0.75)));
        // Moved past the left edge: the empty room counts too.
        assert_eq!(span(100.0, -100.0, 100.0 - 50.0), Some((0.0, 0.75)));
    }
}
