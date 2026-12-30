//! The Heal and Red Eye tools of the Camera Raw window: spots and strokes on
//! the picture, each with the place it takes from.

use egui::{Color32, Painter, Pos2, Stroke, pos2};
use photogon_core::develop::settings::{Repair, RepairKind};
use photogon_core::develop::{Place, Warp, found};

use super::session::{Kit, Session};
use crate::canvas::view::View;
use crate::theme;
use crate::tools::input::{Phase, Pointer};

#[derive(Clone, Copy, PartialEq)]
enum Grab {
    /// A new stroke.
    Draw,
    /// The spot, or where it takes from.
    Spot(Place),
    From(Place),
}

pub struct RepairWork {
    pub kind: RepairKind,
    /// Diameter in full pixels.
    pub size: f32,
    pub feather: f32,
    pub opacity: f32,
    pub chosen: Option<usize>,
    pub marks: bool,
    grab: Option<Grab>,
}

impl Default for RepairWork {
    fn default() -> Self {
        Self {
            kind: RepairKind::Heal,
            size: 60.0,
            feather: 50.0,
            opacity: 100.0,
            chosen: None,
            marks: true,
            grab: None,
        }
    }
}

pub(super) fn is_eye(kit: Kit) -> bool {
    kit == Kit::RedEye
}

/// Whether repair `r` belongs to the tool in hand.
pub(super) fn mine(kit: Kit, r: &Repair) -> bool {
    (r.kind == RepairKind::RedEye) == is_eye(kit)
}

fn middle(r: &Repair) -> Place {
    let n = r.points.len().max(1) as f32;
    let sum = r
        .points
        .iter()
        .fold([0.0; 2], |a, p| [a[0] + p[0], a[1] + p[1]]);
    [sum[0] / n, sum[1] / n]
}

impl Session {
    /// The offset a repair takes from, also when it finds that by itself.
    fn taken_from(&self, r: &Repair) -> Option<Place> {
        if r.kind == RepairKind::RedEye {
            return None;
        }
        let level = self.photo().ready()?.levels.first()?;
        Some(r.from.unwrap_or_else(|| found(level, r)))
    }

    pub(super) fn change_repair(&mut self, change: impl FnOnce(&mut Repair)) {
        if let Some(i) = self.repair.chosen
            && let Some(r) = self.now().repairs.get_mut(i)
        {
            change(r);
        }
    }

    pub(super) fn drop_repair(&mut self) -> bool {
        let Some(i) = self.repair.chosen.take() else {
            return false;
        };
        if i < self.photo().now.repairs.len() {
            self.now().repairs.remove(i);
        }
        true
    }
}

/// Distance in full pixels between two places.
fn apart(a: Place, b: Place, size: (f32, f32)) -> f32 {
    ((a[0] - b[0]) * size.0).hypot((a[1] - b[1]) * size.1)
}

pub(super) fn pointer(s: &mut Session, p: Pointer) {
    let Some(warp) = s.warp() else {
        return;
    };
    let at = warp.place(p.x, p.y);
    let long = warp.from.0.max(warp.from.1);
    match p.phase {
        Phase::Press => s.repair.grab = Some(press(s, at, &warp, long)),
        Phase::Drag => match s.repair.grab {
            Some(Grab::Draw) if !is_eye(s.kit) => {
                let step = s.repair.size * 0.15;
                s.change_repair(|r| {
                    let far = r
                        .points
                        .last()
                        .is_none_or(|q| apart(*q, at, warp.from) > step);
                    if far {
                        r.points.push(at);
                    }
                });
            }
            Some(Grab::Draw) => s.change_repair(|r| {
                // Dragged from the middle of the eye outwards.
                let c = r.points[0];
                r.size = (apart(c, at, warp.from) / long).max(0.002);
            }),
            Some(Grab::Spot(from)) => {
                s.change_repair(|r| {
                    for q in &mut r.points {
                        *q = [q[0] + at[0] - from[0], q[1] + at[1] - from[1]];
                    }
                });
                s.repair.grab = Some(Grab::Spot(at));
            }
            Some(Grab::From(off)) => s.change_repair(|r| {
                let c = middle(r);
                r.from = Some([at[0] - c[0] - off[0], at[1] - c[1] - off[1]]);
            }),
            None => {}
        },
        Phase::Release => {
            if s.repair.grab.take() == Some(Grab::Draw) && !is_eye(s.kit) {
                // From now on it takes from the same place.
                let i = s.repair.chosen.unwrap_or(0);
                let from = s.photo().now.repairs.get(i).cloned();
                let from = from.and_then(|r| s.taken_from(&r));
                s.change_repair(|r| r.from = from);
            }
        }
    }
}

fn press(s: &mut Session, at: Place, warp: &Warp, long: f32) -> Grab {
    let list = s.photo().now.repairs.clone();
    for (i, r) in list.iter().enumerate().rev().filter(|x| mine(s.kit, x.1)) {
        let reach = (r.size * long).max(6.0 / s.view.scale());
        let c = middle(r);
        if s.repair.chosen == Some(i)
            && let Some(off) = s.taken_from(r)
        {
            let source = [c[0] + off[0], c[1] + off[1]];
            if apart(source, at, warp.from) < reach {
                return Grab::From([at[0] - source[0], at[1] - source[1]]);
            }
        }
        if r.points.iter().any(|q| apart(*q, at, warp.from) < reach) {
            s.repair.chosen = Some(i);
            return Grab::Spot(at);
        }
    }
    let made = Repair {
        kind: if is_eye(s.kit) {
            RepairKind::RedEye
        } else {
            s.repair.kind
        },
        points: vec![at],
        size: s.repair.size / 2.0 / long,
        feather: s.repair.feather,
        opacity: s.repair.opacity,
        from: None,
    };
    let list = &mut s.now().repairs;
    list.push(made);
    let last = list.len() - 1;
    s.repair.chosen = Some(last);
    Grab::Draw
}

pub(super) fn draw(s: &Session, painter: &Painter, view: View, at: Option<Pos2>) {
    let Some(warp) = s.warp() else {
        return;
    };
    let long = warp.from.0.max(warp.from.1);
    let on = |p: Place| {
        let (x, y) = warp.output(p);
        view.to_screen(pos2(x, y))
    };
    let ring = |c: Pos2, r: f32, color: Color32| {
        painter.circle_stroke(c, r, Stroke::new(3.0, Color32::from_black_alpha(120)));
        painter.circle_stroke(c, r, Stroke::new(1.2, color));
    };
    for (i, r) in s.photo().now.repairs.iter().enumerate() {
        if !s.repair.marks || !mine(s.kit, r) {
            continue;
        }
        let wide = (r.size * long * view.scale()).max(4.0);
        let chosen = s.repair.chosen == Some(i);
        let color = if chosen {
            theme::accent()
        } else {
            Color32::WHITE
        };
        let line: Vec<Pos2> = r.points.iter().map(|p| on(*p)).collect();
        if !chosen {
            painter.circle_filled(line[line.len() / 2], 4.0, Color32::from_black_alpha(160));
            painter.circle_stroke(line[line.len() / 2], 4.0, Stroke::new(1.2, color));
            continue;
        }
        if line.len() > 1 {
            painter.add(egui::Shape::line(
                line.clone(),
                Stroke::new(1.2, color.gamma_multiply(0.8)),
            ));
        }
        ring(line[0], wide, color);
        ring(line[line.len() - 1], wide, color);
        if let Some(off) = s.taken_from(r) {
            let c = middle(r);
            let (a, b) = (on(c), on([c[0] + off[0], c[1] + off[1]]));
            ring(b, wide, Color32::WHITE);
            let way = (a - b).normalized();
            if (a - b).length() > 2.0 * wide {
                painter.arrow(
                    b + way * wide,
                    way * ((a - b).length() - 2.0 * wide),
                    Stroke::new(1.2, Color32::WHITE),
                );
            }
        }
    }
    if let Some(at) = at
        && s.repair.grab.is_none()
    {
        ring(
            at,
            (s.repair.size / 2.0 * view.scale()).max(3.0),
            Color32::WHITE,
        );
    }
}
