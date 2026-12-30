//! Clicking on the picture for a setting: gray, a color, a line that should
//! be straight, or a slider dragged on what it changes.

use egui::{Color32, Painter, pos2};
use photogon_core::develop::settings::PointColor;
use photogon_core::develop::{balanced, mixer_of, regions};

use super::session::{Pick, Session};
use crate::canvas::view::View;
use crate::tools::input::{Phase, Pointer};
use crate::tools::overlay;

/// The most guides.
pub const GUIDES: usize = 4;
/// The most colors of Point Color.
pub const POINTS: usize = 8;

fn shown(s: &Session, p: &Pointer) -> Option<[f32; 3]> {
    let part = s.shots[0].near.as_ref()?;
    let (x, y) = (
        (p.x * part.scale) as i32 - part.rect.x,
        (p.y * part.scale) as i32 - part.rect.y,
    );
    let b = &part.block;
    if x < 0 || y < 0 || x as usize >= b.w || y as usize >= b.h {
        return None;
    }
    let c = b.px[y as usize * b.w + x as usize];
    Some([c[0], c[1], c[2]])
}

pub(super) fn pointer(s: &mut Session, pick: Pick, p: Pointer) {
    let Some(warp) = s.warp() else {
        return;
    };
    let at = warp.place(p.x, p.y);
    match (pick, p.phase) {
        (Pick::White, Phase::Release) => {
            if let Some(source) = s.photo().ready().cloned() {
                *s.now() = balanced(&source, &s.photo().now.clone(), at);
            }
            s.pick = None;
        }
        (Pick::Point, Phase::Release) => {
            if let Some(color) = shown(s, &p).filter(|_| s.photo().now.points.len() < POINTS) {
                s.now().points.push(PointColor {
                    color,
                    shift: [0.0; 3],
                    range: 50.0,
                });
                s.side.point = s.photo().now.points.len() - 1;
            }
            s.pick = None;
        }
        (Pick::Guide, Phase::Press) => s.line = Some([at, at]),
        (Pick::Guide, Phase::Drag) => {
            if let Some(l) = &mut s.line {
                l[1] = at;
            }
        }
        (Pick::Guide, Phase::Release) => {
            if let Some([a, b]) = s.line.take() {
                let long = ((a[0] - b[0]) * warp.from.0).hypot((a[1] - b[1]) * warp.from.1);
                let list = &mut s.now().geometry.guides;
                if long > 0.03 * warp.from.0.max(warp.from.1) && list.len() < GUIDES {
                    list.push([a, b]);
                }
            }
        }
        (Pick::Curve | Pick::Mixer(_), Phase::Press) => {
            if let Some(c) = shown(s, &p) {
                s.dragging = Some((p.y, c, s.photo().now.clone()));
            }
        }
        (Pick::Curve | Pick::Mixer(_), _) => {
            if let Some((from, c, d)) = s.dragging.clone() {
                let by = (from - p.y) * s.view.scale() * 0.5;
                adjust(s, pick, c, by, &d);
            }
            if p.phase == Phase::Release {
                s.dragging = None;
            }
        }
        _ => {}
    }
}

fn adjust(
    s: &mut Session,
    pick: Pick,
    c: [f32; 3],
    by: f32,
    old: &photogon_core::develop::Develop,
) {
    let moved = |v: f32| (v + by).clamp(-100.0, 100.0).round();
    if let Pick::Mixer(which) = pick {
        let hue = mixer_of(c);
        s.now().mixer[hue][which] = moved(old.mixer[hue][which]);
        s.side.hue = hue;
        return;
    }
    // The region of the curve that this brightness lies in.
    let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let splits = old.curve.splits.map(|v| v / 100.0);
    let own = (0..=100)
        .map(|i| i as f32 / 100.0)
        .min_by(|a, b| {
            let off = |x: f32| (regions(&old.curve, x) - y).abs();
            off(*a).total_cmp(&off(*b))
        })
        .unwrap_or(y);
    let at = 3 - splits.iter().filter(|v| own > **v).count();
    s.now().curve.regions[at] = moved(old.curve.regions[at]);
}

/// The guides of Geometry.
pub(super) fn guides(s: &Session, painter: &Painter, view: View) {
    let Some(warp) = s.warp() else {
        return;
    };
    let drawn = s.photo().now.geometry.guides.iter().chain(&s.line);
    for [a, b] in drawn {
        let on = |p| {
            let (x, y) = warp.output(p);
            view.to_screen(pos2(x, y))
        };
        overlay::line(painter, on(*a), on(*b));
        for p in [on(*a), on(*b)] {
            painter.circle_filled(p, 3.5, Color32::WHITE);
        }
    }
}
