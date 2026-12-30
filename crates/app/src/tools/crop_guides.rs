//! The lines inside the crop box that help to compose a picture.

use egui::{Color32, Painter, Pos2, Shape, Stroke, Ui, pos2};

use super::crop_options::CropOptions;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Guides {
    #[default]
    Thirds,
    Grid,
    Diagonal,
    Triangle,
    GoldenRatio,
    GoldenSpiral,
}

impl Guides {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::Thirds, "Rule of Thirds"),
        (Self::Grid, "Grid"),
        (Self::Diagonal, "Diagonal"),
        (Self::Triangle, "Triangle"),
        (Self::GoldenRatio, "Golden Ratio"),
        (Self::GoldenSpiral, "Golden Spiral"),
    ];

    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|g| g.0 == self).map_or("", |g| g.1)
    }
}

/// When the lines are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum When {
    #[default]
    Always,
    /// Only while the box is being changed.
    Auto,
    Never,
}

const WHEN: [(When, &str); 3] = [
    (When::Auto, "Auto Show Overlay"),
    (When::Always, "Always Show Overlay"),
    (When::Never, "Never Show Overlay"),
];

/// O shows the next kind of lines, Shift+O turns the triangle or the spiral.
pub fn next(o: &mut CropOptions, turn: bool) {
    if turn {
        o.guides_turn = (o.guides_turn + 1) % 4;
        return;
    }
    let at = Guides::ALL.iter().position(|g| g.0 == o.guides);
    o.guides = Guides::ALL[(at.unwrap_or(0) + 1) % Guides::ALL.len()].0;
    if o.guides_when == When::Never {
        o.guides_when = When::Always;
    }
}

/// The menu behind the grid button.
pub fn menu(ui: &mut Ui, o: &mut CropOptions) {
    for (kind, name) in Guides::ALL {
        ui.radio_value(&mut o.guides, kind, name);
    }
    ui.separator();
    for (when, name) in WHEN {
        ui.radio_value(&mut o.guides_when, when, name);
    }
    ui.separator();
    if ui.button("Cycle Overlay\tO").clicked() {
        next(o, false);
    }
    let turns = matches!(o.guides, Guides::Triangle | Guides::GoldenSpiral);
    let button = egui::Button::new("Cycle Orientation\tShift+O");
    if ui.add_enabled(turns, button).clicked() {
        next(o, true);
    }
}

type Line = Vec<(f32, f32)>;

/// The lines for a box `w` by `h`, in parts of its sides.
fn lines(kind: Guides, turn: u8, (w, h): (f32, f32)) -> Vec<Line> {
    let both = |at: &[f32]| -> Vec<Line> {
        at.iter()
            .flat_map(|&t| [vec![(t, 0.0), (t, 1.0)], vec![(0.0, t), (1.0, t)]])
            .collect()
    };
    match kind {
        Guides::Thirds => both(&[1.0 / 3.0, 2.0 / 3.0]),
        Guides::GoldenRatio => both(&[0.382, 0.618]),
        Guides::Grid => {
            let across: Vec<f32> = (1..10).map(|i| i as f32 / 10.0).collect();
            both(&across)
        }
        Guides::Diagonal => {
            let side = w.min(h);
            let (u, v) = (side / w, side / h);
            vec![
                vec![(0.0, 0.0), (u, v)],
                vec![(1.0, 0.0), (1.0 - u, v)],
                vec![(0.0, 1.0), (u, 1.0 - v)],
                vec![(1.0, 1.0), (1.0 - u, 1.0 - v)],
            ]
        }
        Guides::Triangle => {
            // The diagonal, and the straight lines onto it from the two
            // other corners.
            let t = w * w / (w * w + h * h);
            let all = vec![
                vec![(0.0, 1.0), (1.0, 0.0)],
                vec![(0.0, 0.0), (1.0 - t, t)],
                vec![(1.0, 1.0), (t, 1.0 - t)],
            ];
            turned(all, turn % 2)
        }
        Guides::GoldenSpiral => turned(vec![spiral()], turn),
    }
}

/// Mirrored: once left to right, twice upside down as well, three times
/// upside down only.
fn turned(mut all: Vec<Line>, turn: u8) -> Vec<Line> {
    for p in all.iter_mut().flatten() {
        if matches!(turn, 1 | 2) {
            p.0 = 1.0 - p.0;
        }
        if matches!(turn, 2 | 3) {
            p.1 = 1.0 - p.1;
        }
    }
    all
}

/// Quarter circles in the squares that a golden rectangle falls into.
fn spiral() -> Line {
    const GOLDEN: f32 = 1.618_034;
    const STEPS: usize = 16;
    let (mut x, mut y, mut w, mut h) = (0.0f32, 0.0f32, GOLDEN, 1.0f32);
    let mut out = Vec::new();
    for k in 0..10 {
        let (side, middle, from) = match k % 4 {
            0 => (h, (x + h, y + h), 2.0),
            1 => (w, (x, y + w), 3.0),
            2 => (h, (x + w - h, y), 0.0),
            _ => (w, (x + w, y + h - w), 1.0),
        };
        for i in 0..=STEPS {
            let a = (from + i as f32 / STEPS as f32) * std::f32::consts::FRAC_PI_2;
            out.push((
                (middle.0 + side * a.cos()) / GOLDEN,
                middle.1 + side * a.sin(),
            ));
        }
        match k % 4 {
            0 => (x, w) = (x + side, w - side),
            1 => (y, h) = (y + side, h - side),
            2 => w -= side,
            _ => h -= side,
        }
    }
    out
}

/// Draws the lines between the box's `corners`, clockwise from the top left.
pub fn draw(painter: &Painter, corners: [Pos2; 4], o: &CropOptions, changing: bool) {
    if o.guides_when == When::Never || (o.guides_when == When::Auto && !changing) {
        return;
    }
    let (across, down) = (corners[1] - corners[0], corners[3] - corners[0]);
    let size = (across.length().max(1.0), down.length().max(1.0));
    let light = Stroke::new(1.0, Color32::from_white_alpha(110));
    let dark = Stroke::new(1.0, Color32::from_black_alpha(70));
    for line in lines(o.guides, o.guides_turn, size) {
        let points: Vec<Pos2> = line
            .iter()
            .map(|&(u, v)| corners[0] + across * u + down * v)
            .collect();
        let shadow = points.iter().map(|p| pos2(p.x + 1.0, p.y + 1.0)).collect();
        painter.add(Shape::line(shadow, dark));
        painter.add(Shape::line(points, light));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_stays_in_the_box() {
        for (kind, name) in Guides::ALL {
            for turn in 0..4 {
                let all = lines(kind, turn, (300.0, 200.0));
                assert!(!all.is_empty(), "{name}");
                let inside = |v: f32| (-0.001..=1.001).contains(&v);
                let ok = all.iter().flatten().all(|p| inside(p.0) && inside(p.1));
                assert!(ok, "{name} {turn}");
            }
        }
    }

    #[test]
    fn the_triangle_meets_its_diagonal_squarely() {
        let all = lines(Guides::Triangle, 0, (300.0, 200.0));
        let real = |p: (f32, f32)| (p.0 * 300.0, p.1 * 200.0);
        let along = |l: &Line| {
            let (a, b) = (real(l[0]), real(l[1]));
            (b.0 - a.0, b.1 - a.1)
        };
        let (d, side) = (along(&all[0]), along(&all[1]));
        assert!((d.0 * side.0 + d.1 * side.1).abs() < 1.0);
    }

    #[test]
    fn o_goes_round_all_kinds() {
        let mut o = CropOptions::default();
        for (kind, _) in Guides::ALL {
            assert_eq!(o.guides, kind);
            next(&mut o, false);
        }
        assert_eq!(o.guides, Guides::Thirds);
    }
}
