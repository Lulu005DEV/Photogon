//! The planes, the area and the floating picture over the canvas.

use super::draw_float::float;
use egui::{Color32, CursorIcon, Painter, Pos2, Shape, Stroke as Pen, Ui, pos2};
use photogon_core::vanish::{Panel, Sheet, Side};

use super::{Kit, Work, folds};
use crate::canvas::view::View;
use crate::stage::easel::Shown;
use crate::tools::overlay;

const BLUE: Color32 = Color32::from_rgb(70, 160, 255);
const YELLOW: Color32 = Color32::from_rgb(250, 210, 60);

pub(super) struct Eye<'a> {
    pub(super) painter: &'a Painter,
    view: View,
}

impl Eye<'_> {
    pub(super) fn on(&self, p: (f64, f64)) -> Pos2 {
        self.view.to_screen(pos2(p.0 as f32, p.1 as f32))
    }

    pub(super) fn line(&self, a: Option<(f64, f64)>, b: Option<(f64, f64)>, pen: Pen) {
        if let (Some(a), Some(b)) = (a, b) {
            self.painter.line_segment([self.on(a), self.on(b)], pen);
        }
    }
}

pub(super) fn all(w: &mut Work, ui: &Ui, shown: &Shown, over: Option<Pos2>) {
    let eye = Eye {
        painter: &shown.painter,
        view: shown.view,
    };
    let planning = matches!(w.kit, Kit::Edit | Kit::Create);
    for (i, sheet) in w.sheets.iter().enumerate() {
        let Some(sheet) = sheet else {
            continue;
        };
        for (k, panel) in sheet.panels.iter().enumerate() {
            let chosen = planning && w.chosen == Some((i, k));
            let color = if sheet.sound { BLUE } else { YELLOW };
            plane(&eye, sheet, panel, w.squares, (color, planning, chosen));
        }
        if w.kit == Kit::Edit {
            knobs(&eye, w, i, sheet);
        }
    }
    corners(&eye, w, over);
    area(&eye, w);
    float(&eye, w, ui);
    if let Some(at) = over {
        pointer(&eye, w, ui, at);
    }
}

fn plane(
    eye: &Eye,
    sheet: &Sheet,
    p: &Panel,
    squares: f32,
    (color, grid, chosen): (Color32, bool, bool),
) {
    let [l, t, r, b] = p.area;
    if grid {
        let gap = sheet.long() / f64::from(squares.max(1.0));
        let pen = Pen::new(1.0, color.gamma_multiply(if chosen { 0.85 } else { 0.4 }));
        let lines = |from: f64, to: f64| {
            let first = (from / gap).ceil() as i64;
            let last = (to / gap).floor() as i64;
            (first..=last.min(first + 400)).map(move |i| i as f64 * gap)
        };
        for u in lines(l, r) {
            eye.line(p.out(u, t), p.out(u, b), pen);
        }
        for v in lines(t, b) {
            eye.line(p.out(l, v), p.out(r, v), pen);
        }
    }
    let pen = Pen::new(if chosen { 2.5 } else { 1.5 }, color);
    for side in Side::ALL {
        let [a, b] = p.side(side);
        eye.line(p.out(a.0, a.1), p.out(b.0, b.1), pen);
    }
}

fn knobs(eye: &Eye, w: &Work, i: usize, sheet: &Sheet) {
    for c in &w.planes[i].corners {
        overlay::handle(eye.painter, eye.on(*c));
    }
    for k in 0..sheet.panels.len() {
        for side in Side::ALL {
            if let Some(m) = folds::middle(sheet, k, side) {
                overlay::handle(eye.painter, eye.on(m));
            }
        }
    }
}

/// The plane that is being clicked together.
fn corners(eye: &Eye, w: &Work, over: Option<Pos2>) {
    if w.kit != Kit::Create || w.corners.is_empty() {
        return;
    }
    let mut line: Vec<Pos2> = w.corners.iter().map(|c| eye.on(*c)).collect();
    if let Some(p) = over {
        line.push(eye.view.to_screen(p));
        if line.len() == 4 {
            line.push(line[0]);
        }
    }
    let pen = Pen::new(1.5, BLUE);
    eye.painter.add(Shape::line(line.clone(), pen));
    for p in line.iter().take(w.corners.len()) {
        overlay::handle(eye.painter, *p);
    }
}

/// The outline of an area, across folds.
fn area(eye: &Eye, w: &Work) {
    let Some((i, area)) = w.marquee.area else {
        return;
    };
    let Some(sheet) = &w.sheets[i] else {
        return;
    };
    outline(eye, sheet, area, 0.0, 0.0);
    if let Some((u, v)) = w.marquee.from {
        // Where it is being filled from.
        let c = ((area[0] + area[2]) / 2.0, (area[1] + area[3]) / 2.0);
        outline(eye, sheet, area, u - c.0, v - c.1);
    }
}

fn outline(eye: &Eye, sheet: &Sheet, [l, t, r, b]: [f64; 4], du: f64, dv: f64) {
    let at = |u: f64, v: f64| sheet.out(u + du, v + dv);
    let n = 24;
    let steps = |a: f64, b: f64| (0..=n).map(move |k| a + (b - a) * f64::from(k) / f64::from(n));
    let mut round: Vec<Option<(f64, f64)>> = steps(l, r).map(|u| at(u, t)).collect();
    round.extend(steps(t, b).map(|v| at(r, v)));
    round.extend(steps(r, l).map(|u| at(u, b)));
    round.extend(steps(b, t).map(|v| at(l, v)));
    let line: Vec<Pos2> = round.into_iter().flatten().map(|p| eye.on(p)).collect();
    let dark = Pen::new(1.0, Color32::BLACK);
    eye.painter.add(Shape::line(line.clone(), dark));
    let dashes = Shape::dashed_line(&line, Pen::new(1.0, Color32::WHITE), 5.0, 5.0);
    eye.painter.extend(dashes);
}

/// The brush lies on the plane; the stamp shows where it takes from.
fn pointer(eye: &Eye, w: &Work, ui: &Ui, at: Pos2) {
    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    if !matches!(w.kit, Kit::Stamp | Kit::Brush) {
        return;
    }
    let Some((i, u, v)) = w.sheet_at(f64::from(at.x), f64::from(at.y)) else {
        return;
    };
    let Some(sheet) = &w.sheets[i] else {
        return;
    };
    let ring = |u: f64, v: f64, color: Color32| {
        let r = f64::from(w.brush.size) / 2.0;
        let round = (0..=40).filter_map(|k| {
            let (sin, cos) = (f64::from(k) / 40.0 * std::f64::consts::TAU).sin_cos();
            sheet.out(u + cos * r, v + sin * r)
        });
        let line: Vec<Pos2> = round.map(|p| eye.on(p)).collect();
        let dark = Pen::new(2.5, Color32::from_black_alpha(150));
        eye.painter.add(Shape::line(line.clone(), dark));
        eye.painter.add(Shape::line(line, Pen::new(1.0, color)));
    };
    ring(u, v, Color32::WHITE);
    if w.kit == Kit::Stamp
        && let Some((a, b)) = w.brush.taken(i, u, v)
        && let Some(c) = sheet.out(a, b)
    {
        let c = eye.on(c);
        let pen = (1.0, Color32::WHITE);
        eye.painter.hline(c.x - 6.0..=c.x + 6.0, c.y, pen);
        eye.painter.vline(c.x, c.y - 6.0..=c.y + 6.0, pen);
    }
}
