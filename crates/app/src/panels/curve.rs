//! The curve graph: click to add a point, drag to shape, drag a point off
//! the graph or press Delete to remove it. Arrow keys nudge the chosen
//! point, + and - choose the next and the previous one.

use egui::{Color32, Key, Pos2, Sense, Stroke, Ui, vec2};
use photogon_core::adjust::curve_drawn::{MOST_POINTS, is_drawn};

use super::adjust_session::{Held, Session};
use super::curve_draw::{Scale, backdrop, draw, line};
use super::{curve_keys, curve_pencil as pencil, dots};
use crate::theme;

pub use super::curve_draw::bars;

type Points = Vec<(u8, u8)>;

/// How far outside the graph a dragged point lets go, in screen points.
const OFF: f32 = 14.0;

/// `x` between the neighbours of place `at` in `others`.
pub fn between(others: &[(u8, u8)], at: usize, x: u8) -> u8 {
    let low = match at {
        0 => 0,
        at => others[at - 1].0.saturating_add(1),
    };
    let high = others.get(at).map_or(255, |q| q.0.saturating_sub(1));
    x.clamp(low, high.max(low))
}

/// The curves of other channels, drawn thin behind this one.
pub type Others = [(Color32, Points)];

pub fn editor(
    ui: &mut Ui,
    points: &mut Points,
    counts: Option<&[u32; 256]>,
    others: &Others,
    s: &mut Session,
) {
    // In a low panel the graph gets smaller, so that the rows around it fit.
    let room = ui.clip_rect().height() - 170.0;
    let side = ui.available_width().min(room).clamp(120.0, 256.0);
    let (area, response) = ui.allocate_exact_size(vec2(side, side), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Curve"));
    let scale = Scale(area);
    s.point = s.point.filter(|&i| i < points.len());
    for (key, shift) in curve_keys::waiting(ui, &response) {
        if is_drawn(points) {
            continue;
        }
        press(points, &mut s.point, key, shift);
    }
    let (began, down, at) = ui.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.interact_pos(),
        )
    });
    let by_hand = is_drawn(points);
    if by_hand {
        let starts = began && response.contains_pointer() && pencil::on(area, at);
        let level = at.map(|p| scale.value(p));
        pencil::draw(points, s, (starts, down), level);
        (s.point, s.held) = (None, None);
    } else if began
        && response.contains_pointer()
        && let Some(p) = at
    {
        s.held = grab(points, scale, p);
    }
    if !down {
        s.held = None;
    }
    if let (Some(held), Some(p)) = (&s.held, at) {
        let gone = !area.expand(OFF).contains(p) && held.others.len() >= 2;
        points.clone_from(&held.others);
        s.point = (!gone).then_some(held.at);
        if !gone {
            let (x, y) = scale.value(p);
            points.insert(held.at, (between(&held.others, held.at, x), y));
        }
    }
    let level = s.under.map(|c| {
        let v = match s.channel {
            0 => 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2],
            n => c[n.min(3) - 1],
        };
        (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
    });
    let color = dots::color(s.channels.get(s.channel).copied().unwrap_or(""));
    backdrop(ui, area, counts, color);
    for (c, other) in others {
        line(ui, scale, other, Stroke::new(1.0, *c));
    }
    let ink = color.unwrap_or_else(theme::text);
    draw(ui, scale, points, (s.point, level), ink);
}

/// Picks up the point at `p`, or puts a new one there.
fn grab(points: &mut Points, scale: Scale, p: Pos2) -> Option<Held> {
    let near = points
        .iter()
        .map(|&q| scale.screen(q).distance(p))
        .enumerate()
        .filter(|(_, d)| *d < 9.0)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let at = match near {
        Some((at, _)) => at,
        None if points.len() >= MOST_POINTS => return None,
        None => {
            let (x, y) = scale.value(p);
            let at = points.partition_point(|q| q.0 < x);
            points.insert(at, (x, y));
            at
        }
    };
    let mut others = points.clone();
    others.remove(at);
    Some(Held { others, at })
}

fn press(points: &mut Points, chosen: &mut Option<usize>, key: Key, shift: bool) {
    let n = points.len();
    match (key, *chosen) {
        (Key::Plus | Key::Equals, at) => *chosen = Some(at.map_or(0, |i| (i + 1) % n.max(1))),
        (Key::Minus, at) => *chosen = Some(at.map_or(n, |i| if i == 0 { n } else { i }) - 1),
        (Key::Delete | Key::Backspace, Some(i)) if n > 2 => {
            points.remove(i);
            *chosen = None;
        }
        (Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown, Some(i)) => {
            let by = if shift { 10 } else { 1 };
            let (x, y) = points.remove(i);
            let (mut nx, mut ny) = (x, y);
            match key {
                Key::ArrowLeft => nx = x.saturating_sub(by),
                Key::ArrowRight => nx = x.saturating_add(by),
                Key::ArrowUp => ny = y.saturating_add(by),
                _ => ny = y.saturating_sub(by),
            }
            points.insert(i, (between(points, i, nx), ny));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_choose_nudge_and_remove_points() {
        let mut p: Points = vec![(0, 0), (100, 120), (255, 255)];
        let mut at = None;
        press(&mut p, &mut at, Key::Plus, false);
        press(&mut p, &mut at, Key::Equals, false);
        assert_eq!(at, Some(1));
        press(&mut p, &mut at, Key::ArrowUp, true);
        press(&mut p, &mut at, Key::ArrowLeft, false);
        assert_eq!(p[1], (99, 130));
        press(&mut p, &mut at, Key::Delete, false);
        assert_eq!((p.len(), at), (2, None));
        press(&mut p, &mut at, Key::Minus, false);
        assert_eq!(at, Some(1));
        press(&mut p, &mut at, Key::Delete, false);
        assert_eq!(p.len(), 2, "two points always stay");
        press(&mut p, &mut at, Key::Plus, false);
        assert_eq!(at, Some(0), "round to the first");
    }
}
