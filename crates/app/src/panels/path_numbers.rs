//! The part of the Paths panel that moves, scales, turns and flips a path by
//! number.

use egui::{DragValue, Id, Ui};
use kurbo::Affine;
use photogon_core::doc::PenPath;

use crate::app::PhotogonApp;

/// What the number boxes hold between frames.
#[derive(Clone)]
struct Numbers {
    scale: [f32; 2],
    turn: f32,
    shift: [f32; 2],
}

impl Default for Numbers {
    fn default() -> Self {
        Self {
            scale: [100.0, 100.0],
            turn: 0.0,
            shift: [0.0, 0.0],
        }
    }
}

/// Moves `path` (or only the subpaths in `subs`) through the map `make`
/// builds from the middle of what is moved.
fn apply(path: &mut PenPath, subs: &[usize], make: impl Fn(kurbo::Point) -> Affine) {
    let chosen = |i: usize| subs.is_empty() || subs.contains(&i);
    let mut part = PenPath {
        name: String::new(),
        subpaths: path
            .subpaths
            .iter()
            .enumerate()
            .filter(|(i, _)| chosen(*i))
            .map(|(_, s)| s.clone())
            .collect(),
        ..PenPath::default()
    };
    let Some(bounds) = part.point_bounds() else {
        return;
    };
    part.transform(make(bounds.center()));
    let mut moved = part.subpaths.into_iter();
    for (i, sub) in path.subpaths.iter_mut().enumerate() {
        if chosen(i)
            && let Some(m) = moved.next()
        {
            *sub = m;
        }
    }
}

fn about(centre: kurbo::Point, m: Affine) -> Affine {
    Affine::translate(centre.to_vec2()) * m * Affine::translate(-centre.to_vec2())
}

fn transform(app: &mut PhotogonApp, label: &str, make: impl Fn(kurbo::Point) -> Affine) {
    let subs = app.tools.pen.pick.subs.clone();
    if let Some(tab) = app.tabs.get_mut(app.current) {
        let place = app.tools.pen.place(tab);
        tab.edit(label, |doc| {
            if let Some(mut path) = place.open(doc) {
                apply(&mut path, &subs, &make);
            }
        });
    }
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let id = Id::NULL.with("paths-numbers");
    let mut n: Numbers = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let picked = !app.tools.pen.pick.subs.is_empty();
    ui.label(if picked {
        "Transform the picked subpaths"
    } else {
        "Transform the whole path"
    });
    let row = |ui: &mut Ui, name: &str, a: &mut f32, b: Option<&mut f32>, unit: &str| {
        ui.horizontal(|ui| {
            let label = ui.label(name);
            ui.add(DragValue::new(a).suffix(unit).speed(0.5))
                .labelled_by(label.id);
            if let Some(b) = b {
                ui.add(DragValue::new(b).suffix(unit).speed(0.5));
            }
        });
    };
    let [sx, sy] = &mut n.scale;
    row(ui, "Scale", sx, Some(sy), "%");
    row(ui, "Rotate", &mut n.turn, None, "°");
    let [dx, dy] = &mut n.shift;
    row(ui, "Move", dx, Some(dy), " px");
    ui.horizontal_wrapped(|ui| {
        if ui.button("Apply").clicked() {
            let (s, t, d) = (n.scale, n.turn, n.shift);
            transform(app, "Transform path", |c| {
                let scale =
                    Affine::scale_non_uniform(f64::from(s[0]) / 100.0, f64::from(s[1]) / 100.0);
                let turn = Affine::rotate(f64::from(t).to_radians());
                Affine::translate((f64::from(d[0]), f64::from(d[1]))) * about(c, turn * scale)
            });
            n = Numbers::default();
        }
        if ui.button("Flip horizontal").clicked() {
            transform(app, "Flip path horizontally", |c| {
                about(c, Affine::scale_non_uniform(-1.0, 1.0))
            });
        }
        if ui.button("Flip vertical").clicked() {
            transform(app, "Flip path vertically", |c| {
                about(c, Affine::scale_non_uniform(1.0, -1.0))
            });
        }
    });
    ui.data_mut(|d| d.insert_temp(id, n));
}
