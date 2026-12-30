//! Custom shapes: outlines you draw with the Pen tool and keep to stamp out
//! again at any size. Each is stored in a 1 x 1 box.

use std::path::Path;

use kurbo::Shape;
use serde::{Deserialize, Serialize};

use super::bez_of;
use crate::doc::{PathCmd, PenPath};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomShape {
    pub name: String,
    /// Drawn in a box from (0, 0) to (1, 1).
    pub commands: Vec<PathCmd>,
    /// Width over height of the original drawing.
    pub aspect: f32,
}

impl CustomShape {
    /// Stretches `commands` into the unit box. `None` if they enclose nothing.
    pub fn new(name: &str, commands: &[PathCmd]) -> Option<Self> {
        let b = bez_of(commands).bounding_box();
        let (w, h) = (b.width(), b.height());
        if commands.len() < 3 || w < 1e-6 || h < 1e-6 {
            return None;
        }
        let at = |p: [f32; 2]| {
            [
                ((f64::from(p[0]) - b.x0) / w) as f32,
                ((f64::from(p[1]) - b.y0) / h) as f32,
            ]
        };
        let commands = commands
            .iter()
            .map(|c| match *c {
                PathCmd::Move(p) => PathCmd::Move(at(p)),
                PathCmd::Line(p) => PathCmd::Line(at(p)),
                PathCmd::Cubic(a, c, d) => PathCmd::Cubic(at(a), at(c), at(d)),
                PathCmd::Close => PathCmd::Close,
            })
            .collect();
        Some(Self {
            name: name.to_owned(),
            commands,
            aspect: (w / h) as f32,
        })
    }

    pub fn from_pen(name: &str, path: &PenPath) -> Option<Self> {
        Self::new(name, &path.commands())
    }
}

fn polygon(name: &str, points: &[(f32, f32)]) -> CustomShape {
    let mut commands: Vec<PathCmd> = points
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            if i == 0 {
                PathCmd::Move([x, y])
            } else {
                PathCmd::Line([x, y])
            }
        })
        .collect();
    commands.push(PathCmd::Close);
    CustomShape::new(name, &commands).unwrap_or_else(|| CustomShape {
        name: name.to_owned(),
        commands: Vec::new(),
        aspect: 1.0,
    })
}

/// A few plain shapes to start the library with, drawn for Photogon.
pub fn starters() -> Vec<CustomShape> {
    let c = |a: (f32, f32), b: (f32, f32), p: (f32, f32)| {
        PathCmd::Cubic([a.0, a.1], [b.0, b.1], [p.0, p.1])
    };
    let heart = [
        PathCmd::Move([0.5, 1.0]),
        c((0.2, 0.8), (0.0, 0.55), (0.0, 0.3)),
        c((0.0, 0.1), (0.15, 0.0), (0.27, 0.0)),
        c((0.4, 0.0), (0.47, 0.08), (0.5, 0.2)),
        c((0.53, 0.08), (0.6, 0.0), (0.73, 0.0)),
        c((0.85, 0.0), (1.0, 0.1), (1.0, 0.3)),
        c((1.0, 0.55), (0.8, 0.8), (0.5, 1.0)),
        PathCmd::Close,
    ];
    let crescent = [
        PathCmd::Move([0.5, 0.0]),
        c((0.22, 0.0), (0.0, 0.22), (0.0, 0.5)),
        c((0.0, 0.78), (0.22, 1.0), (0.5, 1.0)),
        c((0.25, 0.8), (0.25, 0.2), (0.5, 0.0)),
        PathCmd::Close,
    ];
    let k = 0.552_284_8_f32 * 0.12;
    let bubble = [
        PathCmd::Move([0.12, 0.0]),
        PathCmd::Line([0.88, 0.0]),
        c((0.88 + k, 0.0), (1.0, 0.12 - k), (1.0, 0.12)),
        PathCmd::Line([1.0, 0.63]),
        c((1.0, 0.63 + k), (0.88 + k, 0.75), (0.88, 0.75)),
        PathCmd::Line([0.4, 0.75]),
        PathCmd::Line([0.12, 1.0]),
        PathCmd::Line([0.18, 0.75]),
        PathCmd::Line([0.12, 0.75]),
        c((0.12 - k, 0.75), (0.0, 0.63 + k), (0.0, 0.63)),
        PathCmd::Line([0.0, 0.12]),
        c((0.0, 0.12 - k), (0.12 - k, 0.0), (0.12, 0.0)),
        PathCmd::Close,
    ];
    let from = |name: &str, cmds: &[PathCmd]| CustomShape::new(name, cmds);
    let mut out = vec![
        polygon(
            "Arrow",
            &[
                (0.0, 0.35),
                (0.6, 0.35),
                (0.6, 0.1),
                (1.0, 0.5),
                (0.6, 0.9),
                (0.6, 0.65),
                (0.0, 0.65),
            ],
        ),
        polygon(
            "Cross",
            &[
                (0.35, 0.0),
                (0.65, 0.0),
                (0.65, 0.35),
                (1.0, 0.35),
                (1.0, 0.65),
                (0.65, 0.65),
                (0.65, 1.0),
                (0.35, 1.0),
                (0.35, 0.65),
                (0.0, 0.65),
                (0.0, 0.35),
                (0.35, 0.35),
            ],
        ),
        polygon(
            "Lightning bolt",
            &[
                (0.62, 0.0),
                (0.12, 0.56),
                (0.44, 0.56),
                (0.3, 1.0),
                (0.88, 0.4),
                (0.55, 0.4),
                (0.75, 0.0),
            ],
        ),
    ];
    out.extend(from("Heart", &heart));
    out.extend(from("Crescent", &crescent));
    out.extend(from("Speech bubble", &bubble));
    out
}

/// Reads the library file; problems come back as notes, not failures.
pub fn load(path: &Path) -> (Vec<CustomShape>, Vec<String>) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return (Vec::new(), Vec::new());
    };
    match serde_json::from_str(&text) {
        Ok(list) => (list, Vec::new()),
        Err(e) => (
            Vec::new(),
            vec![format!("Custom shapes could not be read: {e}")],
        ),
    }
}

pub fn save(path: &Path, shapes: &[CustomShape]) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(shapes).map_err(std::io::Error::other)?;
    std::fs::write(path, text)
}
