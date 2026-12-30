//! The Warp mode: its surface can be pulled anywhere, cut into more patches,
//! or set to one of the named shapes.

use egui::{Color32, ComboBox, Painter, Pos2, Stroke, Ui, pos2};
use kurbo::{Point, Rect};
use photogon_core::doc::{TextWarp, WarpStyle};
use photogon_core::text::Bend;
use photogon_core::transform::Lattice;

use super::drag::Grip;
use super::{Session, refresh};
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::icons;
use crate::theme;
use crate::tools::overlay::{handle, line};

/// A cut that waits for a click on the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Cross,
    /// Top to bottom.
    Down,
    /// Side to side.
    Across,
}

fn pos(p: [f64; 2]) -> Pos2 {
    pos2(p[0] as f32, p[1] as f32)
}

/// Whether control point `k` can be taken hold of: the corners of patches
/// and the handles along their sides, not the ones in the middle.
fn is_handle(l: &Lattice, k: usize) -> bool {
    let (x, y) = (k % l.wide(), k / l.wide());
    x.is_multiple_of(3) || y.is_multiple_of(3)
}

fn is_corner(l: &Lattice, k: usize) -> bool {
    let (x, y) = (k % l.wide(), k / l.wide());
    x.is_multiple_of(3) && y.is_multiple_of(3)
}

/// The surface of a named shape over the box between `corners`.
pub fn shaped(w: &TextWarp, size: (f64, f64), corners: [Pos2; 4]) -> Lattice {
    let bend = Bend::new(w, Rect::new(0.0, 0.0, size.0, size.1));
    let c = corners.map(|p| (f64::from(p.x), f64::from(p.y)));
    let place = |u: f64, v: f64| {
        let p = Point::new(u * size.0, v * size.1);
        let q = bend.as_ref().map_or(p, |b| b.at(p));
        // The box may lie turned or stretched on the canvas.
        let (s, t) = (q.x / size.0, q.y / size.1);
        let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
        [
            mix(mix(c[0].0, c[1].0, s), mix(c[3].0, c[2].0, s), t),
            mix(mix(c[0].1, c[1].1, s), mix(c[3].1, c[2].1, s), t),
        ]
    };
    Lattice::fit(place, 3, 3)
}

/// What the pointer takes hold of; a waiting cut is made first.
pub fn press(s: &mut Session, at: Pos2, reach: f32) -> Option<Grip> {
    let spot = [f64::from(at.x), f64::from(at.y)];
    if let Some(cut) = s.cut.take() {
        let (u, v) = s.grid.place_of(spot)?;
        if cut != Cut::Across {
            s.grid.split_across(u);
        }
        if cut != Cut::Down {
            s.grid.split_down(v);
        }
        s.shape = None;
        return None;
    }
    let near = s
        .grid
        .points
        .iter()
        .enumerate()
        .filter(|(k, _)| is_handle(&s.grid, *k))
        .map(|(k, p)| (k, pos(*p).distance(at)))
        .filter(|(_, d)| *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    match near {
        Some((k, _)) => Some(Grip::Point(k)),
        None => {
            let (u, v) = s.grid.place_of(spot)?;
            Some(Grip::Surface(u as f32, v as f32))
        }
    }
}

pub fn draw(s: &Session, painter: &Painter, view: View) {
    let l = &s.grid;
    let screen = |p: [f64; 2]| view.to_screen(pos(p));
    let steps = 24;
    let place = |i: i32| f64::from(i) / f64::from(steps);
    // The lines where patches meet; a single patch is drawn in thirds.
    let lines = |edges: &[f64]| {
        if edges.len() > 2 {
            edges.to_vec()
        } else {
            vec![0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]
        }
    };
    let curve = |points: Vec<Pos2>| {
        for pair in points.windows(2) {
            line(painter, pair[0], pair[1]);
        }
    };
    for v in lines(&l.down) {
        curve((0..=steps).map(|i| screen(l.at(place(i), v))).collect());
    }
    for u in lines(&l.across) {
        curve((0..=steps).map(|i| screen(l.at(u, place(i)))).collect());
    }
    let wide = l.wide();
    let arm = Stroke::new(1.0, Color32::from_white_alpha(150));
    for (k, p) in l.points.iter().enumerate() {
        if !is_handle(l, k) || is_corner(l, k) {
            continue;
        }
        // The arm from the corner it belongs to.
        let (x, y) = (k % wide, k / wide);
        let home = |v: usize| match v % 3 {
            1 => v - 1,
            2 => v + 1,
            _ => v,
        };
        let corner = l.points[home(y) * wide + home(x)];
        let (from, to) = (screen(corner), screen(*p));
        painter.line_segment([from, to], arm);
        painter.circle_filled(to, 4.0, theme::mark());
        painter.circle_stroke(to, 4.0, Stroke::new(1.0, Color32::BLACK));
    }
    for (k, p) in l.points.iter().enumerate() {
        if is_corner(l, k) {
            handle(painter, screen(*p));
        }
    }
}

const GRIDS: [(usize, &str); 4] = [(1, "Default"), (3, "3 x 3"), (4, "4 x 4"), (5, "5 x 5")];

/// Split, Grid, Warp and the shape's numbers in the options bar.
pub fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let Some(s) = &mut app.transform else {
        return;
    };
    let before = (s.grid.clone(), s.shape);
    ui.label("Split:");
    for (cut, picture, tip) in [
        (Cut::Cross, icons::SPLIT_CROSS, "Split the warp crosswise"),
        (Cut::Down, icons::SPLIT_DOWN, "Split the warp vertically"),
        (
            Cut::Across,
            icons::SPLIT_ACROSS,
            "Split the warp horizontally",
        ),
    ] {
        let on = s.cut == Some(cut);
        if icons::prim_button(ui, picture, tip, on, 24.0).clicked() {
            s.cut = (!on).then_some(cut);
        }
    }
    let size = (s.grid.across.len() - 1, s.grid.down.len() - 1);
    let shown = GRIDS
        .iter()
        .find(|g| (g.0, g.0) == size)
        .map_or("Custom", |g| g.1);
    let label = ui.label("Grid:");
    ComboBox::from_id_salt("warp-grid")
        .selected_text(shown)
        .width(74.0)
        .show_ui(ui, |ui| {
            for (n, name) in GRIDS {
                if ui.selectable_label(shown == name, name).clicked() {
                    s.grid = s.grid.regrid(n, n);
                }
            }
        })
        .response
        .labelled_by(label.id);
    shapes(ui, s);
    if before != (s.grid.clone(), s.shape) {
        if s.shape != before.1
            && let Some(shape) = &s.shape
        {
            let b = s.bounds;
            s.grid = shaped(shape, (f64::from(b.w), f64::from(b.h)), s.quad);
        }
        s.touched = true;
        refresh(app, &ctx);
    }
}

fn shapes(ui: &mut Ui, s: &mut Session) {
    let label = ui.label("Warp:");
    ComboBox::from_id_salt("warp-shape")
        .selected_text(s.shape.map_or("Custom", |w| w.style.label()))
        .width(96.0)
        .height(420.0)
        .show_ui(ui, |ui| {
            if ui.selectable_label(s.shape.is_none(), "Custom").clicked() {
                s.shape = None;
            }
            ui.separator();
            for style in WarpStyle::ALL {
                let on = s.shape.is_some_and(|w| w.style == style);
                if ui.selectable_label(on, style.label()).clicked() {
                    s.shape = Some(match s.shape {
                        Some(w) => TextWarp { style, ..w },
                        None => TextWarp::new(style),
                    });
                }
            }
        })
        .response
        .labelled_by(label.id);
    let Some(w) = &mut s.shape else {
        return;
    };
    let turn = "Change the direction of the warp";
    if icons::prim_button(ui, icons::SPLIT_DOWN, turn, w.vertical, 24.0).clicked() {
        w.vertical = !w.vertical;
    }
    for (name, v) in [
        ("Bend:", &mut w.bend),
        ("H:", &mut w.h_distort),
        ("V:", &mut w.v_distort),
    ] {
        let label = ui.label(name);
        let mut percent = *v * 100.0;
        let field = egui::DragValue::new(&mut percent)
            .range(-100.0..=100.0)
            .max_decimals(1)
            .suffix("%");
        if ui.add(field).labelled_by(label.id).changed() {
            *v = percent / 100.0;
        }
    }
}
