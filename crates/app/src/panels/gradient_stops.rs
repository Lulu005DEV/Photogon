//! The marks on a gradient bar: opacity stops on its upper edge, color stops
//! on its lower edge, and the middles between them.

use egui::{Color32, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, WidgetInfo, pos2, vec2};

use crate::theme;

/// The height of a strip of marks, and how much of it lies on the bar.
pub const STRIP: f32 = 18.0;
pub const ON_BAR: f32 = 8.0;
/// How far from the bar a mark lets go, in screen points.
const OFF: f32 = 34.0;

/// One stop as the strip shows it.
pub struct Mark {
    pub pos: f32,
    pub color: Color32,
    /// The middle of the gap after it.
    pub mid: f32,
}

/// What was done to the marks in this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Choose(usize),
    Move(usize, f32),
    /// The middle after this stop.
    Middle(usize, f32),
    /// Pulled off the strip.
    Remove(usize),
    /// A click where there is no mark.
    Add(f32),
}

/// Which side of the bar the strip is on, and what its marks are called.
#[derive(Clone, Copy)]
pub struct Side {
    pub below: bool,
    pub name: &'static str,
}

/// A round mark in its color, with a tip towards the middle of the bar.
fn drop(middle: Pos2, below: bool, color: Color32, chosen: bool) -> [Shape; 3] {
    let up = if below { -1.0 } else { 1.0 };
    let at = |x: f32, y: f32| pos2(middle.x + x, middle.y + y * up);
    let (edge, wide) = if chosen {
        (theme::accent(), 2.2)
    } else {
        (Color32::WHITE, 1.5)
    };
    let tip = vec![at(-3.4, 4.2), at(3.4, 4.2), at(0.0, 9.0)];
    let c = at(0.0, -1.0);
    [
        Shape::convex_polygon(tip, edge, Stroke::NONE),
        // A dark rim, for white marks on a white part of the bar.
        Shape::circle_filled(c, 7.2, Color32::from_black_alpha(110)),
        Shape::Circle(egui::epaint::CircleShape {
            center: c,
            radius: 5.6,
            fill: color,
            stroke: Stroke::new(wide, edge),
        }),
    ]
}

/// Draws a strip and hands back what was done with it.
pub fn strip(
    ui: &mut Ui,
    bar: Rect,
    area: Rect,
    side: Side,
    marks: &[Mark],
    chosen: Option<usize>,
) -> Option<Act> {
    let id = |part: &str, i: usize| ui.scope_id().with((side.name, part, i));
    let place = |t: f32| bar.left() + bar.width() * t;
    let along = |p: Pos2| ((p.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
    let y = area.center().y;
    let mut act = None;
    let empty: Id = id("empty", 0);
    let ground = ui.interact(area, empty, Sense::click());
    if let Some(at) = ground.interact_pointer_pos().filter(|_| ground.clicked()) {
        act = Some(Act::Add(along(at)));
    }
    if let Some(c) = chosen {
        // The middles on both sides of the chosen stop.
        for i in [c.checked_sub(1), Some(c)].into_iter().flatten() {
            let (Some(a), Some(b)) = (marks.get(i), marks.get(i + 1)) else {
                continue;
            };
            let at = pos2(place(a.pos + (b.pos - a.pos) * a.mid), y);
            let area = Rect::from_center_size(at, vec2(9.0, 11.0));
            let response = ui.interact(area, id("middle", i), Sense::drag());
            let label = format!("{} middle {}", side.name, i + 1);
            response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &label));
            if let Some(p) = response.interact_pointer_pos()
                && response.dragged()
                && b.pos > a.pos
            {
                let part = (along(p) - a.pos) / (b.pos - a.pos);
                act = Some(Act::Middle(i, part.clamp(0.05, 0.95)));
            }
            let diamond = [(0.0, -4.0), (4.0, 0.0), (0.0, 4.0), (-4.0, 0.0)];
            let points = diamond.map(|(x, y)| at + vec2(x, y)).to_vec();
            let edge = Stroke::new(1.0, Color32::WHITE);
            ui.painter()
                .add(Shape::convex_polygon(points, theme::surround(), edge));
        }
    }
    // The chosen mark is handled last, so it is on top where two overlap.
    let others = (0..marks.len()).filter(|&i| Some(i) != chosen);
    for i in others.chain(chosen.filter(|c| *c < marks.len())) {
        let middle = pos2(place(marks[i].pos), y);
        let rect = Rect::from_center_size(middle, vec2(14.0, STRIP));
        let response = ui.interact(rect, id("stop", i), Sense::click_and_drag());
        let label = format!("{} {}", side.name, i + 1);
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &label));
        if response.clicked() || response.drag_started() {
            act = Some(Act::Choose(i));
        } else if response.dragged()
            && let Some(at) = response.interact_pointer_pos()
        {
            let far = (at.y - y).abs() > OFF;
            act = Some(if far && marks.len() > 2 {
                Act::Remove(i)
            } else {
                Act::Move(i, along(at))
            });
        }
        let shapes = drop(middle, side.below, marks[i].color, Some(i) == chosen);
        ui.painter().extend(shapes);
    }
    act
}
