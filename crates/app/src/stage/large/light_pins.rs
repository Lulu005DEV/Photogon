//! The lights of Lighting Effects over the picture.

use egui::{Color32, CursorIcon, Pos2, Shape, Stroke, pos2};
use photogon_core::filter::window::{Large, Light, LightKind};

use super::Work;
use crate::stage::easel::Shown;
use crate::theme;
use crate::tools::input::Phase;

#[derive(Default)]
pub struct State {
    pub pick: usize,
    hold: Option<(Hold, Pos2, Light)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    Lamp,
    Aim,
    Edge,
}

/// A light over the middle of the picture.
pub(super) fn first(size: (f32, f32)) -> Light {
    let near = size.0.min(size.1);
    Light {
        kind: LightKind::Spot,
        on: true,
        color: [1.0, 1.0, 1.0],
        intensity: 0.5,
        at: (size.0 * 0.3, size.1 * 0.2),
        height: near * 0.6,
        aim: (size.0 * 0.5, size.1 * 0.5),
        size: near * 0.35,
        hotspot: 0.4,
    }
}

fn spot(p: (f32, f32)) -> Pos2 {
    pos2(p.0, p.1)
}

/// The middle of the ring that shows how large the light is.
fn center(l: &Light) -> Pos2 {
    match l.kind {
        LightKind::Point => spot(l.at),
        _ => spot(l.aim),
    }
}

pub(super) fn pointers(w: &mut Work, shown: &Shown) {
    let reach = 9.0 / shown.view.scale();
    for p in &shown.pointers {
        let at = pos2(p.x, p.y);
        match p.phase {
            Phase::Press => {
                let found = found(w, at, reach);
                w.light.hold = None;
                if let Some((i, hold, light)) = found {
                    w.note_step();
                    w.light.pick = i;
                    w.light.hold = Some((hold, at, light));
                }
            }
            _ => follow(w, at),
        }
        if p.phase == Phase::Release {
            w.light.hold = None;
        }
    }
}

fn found(w: &Work, at: Pos2, reach: f32) -> Option<(usize, Hold, Light)> {
    let Large::Lighting(all) = &w.large else {
        return None;
    };
    let lights = &all.lights;
    // The chosen one first.
    let pick = w.light.pick;
    let order = std::iter::once(pick).chain((0..lights.len()).filter(|i| *i != pick));
    for i in order {
        let Some(l) = lights.get(i) else {
            continue;
        };
        if spot(l.at).distance(at) <= reach {
            return Some((i, Hold::Lamp, *l));
        }
        if i != pick {
            continue;
        }
        if l.kind != LightKind::Point && spot(l.aim).distance(at) <= reach {
            return Some((i, Hold::Aim, *l));
        }
        let off = center(l).distance(at) - l.size;
        if l.kind != LightKind::Infinite && off.abs() <= reach {
            return Some((i, Hold::Edge, *l));
        }
    }
    None
}

fn follow(w: &mut Work, at: Pos2) {
    let Some((hold, from, was)) = w.light.hold else {
        return;
    };
    let Large::Lighting(all) = &mut w.large else {
        return;
    };
    let Some(l) = all.lights.get_mut(w.light.pick) else {
        return;
    };
    let by = at - from;
    match hold {
        Hold::Lamp => l.at = (was.at.0 + by.x, was.at.1 + by.y),
        Hold::Aim => l.aim = (was.aim.0 + by.x, was.aim.1 + by.y),
        Hold::Edge => l.size = center(&was).distance(at).max(2.0),
    }
    w.look.touch();
}

pub(super) fn draw(w: &Work, shown: &Shown) {
    let Large::Lighting(all) = &w.large else {
        return;
    };
    let (painter, view) = (&shown.painter, shown.view);
    let dark = Color32::from_black_alpha(140);
    for (i, l) in all.lights.iter().enumerate() {
        let at = view.to_screen(spot(l.at));
        let [r, g, b] = l.color.map(|v| (v * 255.0) as u8);
        if i == w.light.pick {
            let line = Stroke::new(1.0, Color32::WHITE);
            if l.kind != LightKind::Point {
                let aim = view.to_screen(spot(l.aim));
                painter.line_segment([at, aim], Stroke::new(3.0, dark));
                painter.line_segment([at, aim], line);
                let white = Color32::WHITE;
                painter.circle(aim, 4.0, white, Stroke::new(1.0, dark));
            }
            if l.kind != LightKind::Infinite {
                let (c, size) = (view.to_screen(center(l)), l.size * view.scale());
                painter.circle_stroke(c, size, Stroke::new(3.0, dark));
                painter.circle_stroke(c, size, line);
                if l.kind == LightKind::Spot {
                    let ring = |k: i32| {
                        let a = k as f32 / 48.0 * std::f32::consts::TAU;
                        c + egui::Vec2::angled(a) * size * l.hotspot
                    };
                    let points: Vec<Pos2> = (0..=48).map(ring).collect();
                    painter.extend(Shape::dashed_line(&points, line, 4.0, 4.0));
                }
            }
        }
        let edge = if i == w.light.pick {
            theme::mark()
        } else {
            Color32::WHITE
        };
        let fill = if l.on {
            Color32::from_rgb(r, g, b)
        } else {
            Color32::from_gray(60)
        };
        painter.circle(at, 7.0, fill, Stroke::new(4.0, dark));
        painter.circle_stroke(at, 7.0, Stroke::new(2.0, edge));
    }
    if shown.over.is_some() {
        shown.response.ctx.set_cursor_icon(CursorIcon::Crosshair);
    }
}
