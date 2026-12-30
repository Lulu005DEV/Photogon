//! Small original pictures for path operations and the Paths panel.

use super::Prim::{self, Dashes, Dot, Line, Loop, Ring, Solid};

const BACK: Prim = Loop(&[(3.0, 3.0), (15.0, 3.0), (15.0, 15.0), (3.0, 15.0)]);
const FRONT: Prim = Loop(&[(9.0, 9.0), (21.0, 9.0), (21.0, 21.0), (9.0, 21.0)]);
const OVERLAP: Prim = Solid(&[(9.0, 9.0), (15.0, 9.0), (15.0, 15.0), (9.0, 15.0)]);

pub const NEW_LAYER: &[Prim] = &[Loop(&[(4.0, 5.0), (20.0, 5.0), (20.0, 19.0), (4.0, 19.0)])];
pub const ADD: &[Prim] = &[
    Solid(&[(3.0, 3.0), (15.0, 3.0), (15.0, 15.0), (3.0, 15.0)]),
    Solid(&[(9.0, 9.0), (21.0, 9.0), (21.0, 21.0), (9.0, 21.0)]),
];
pub const SUBTRACT: &[Prim] = &[
    Solid(&[(3.0, 3.0), (15.0, 3.0), (15.0, 9.0), (3.0, 9.0)]),
    Solid(&[(3.0, 9.0), (9.0, 9.0), (9.0, 15.0), (3.0, 15.0)]),
    FRONT,
];
pub const INTERSECT: &[Prim] = &[BACK, FRONT, OVERLAP];
pub const EXCLUDE: &[Prim] = &[
    Solid(&[(3.0, 3.0), (15.0, 3.0), (15.0, 9.0), (3.0, 9.0)]),
    Solid(&[(3.0, 9.0), (9.0, 9.0), (9.0, 15.0), (3.0, 15.0)]),
    Solid(&[(15.0, 9.0), (21.0, 9.0), (21.0, 21.0), (15.0, 21.0)]),
    Solid(&[(9.0, 15.0), (15.0, 15.0), (15.0, 21.0), (9.0, 21.0)]),
];
/// Sheets lying over each other.
pub const ARRANGE: &[Prim] = &[
    Loop(&[(12.0, 3.0), (21.0, 8.0), (12.0, 13.0), (3.0, 8.0)]),
    Line(&[(3.0, 12.0), (12.0, 17.0), (21.0, 12.0)]),
    Line(&[(3.0, 16.0), (12.0, 21.0), (21.0, 16.0)]),
];

pub const FILL: &[Prim] = &[Dot(12.0, 12.0, 8.0)];
pub const STROKE: &[Prim] = &[Ring(12.0, 12.0, 8.0), Ring(12.0, 12.0, 6.6)];
pub const SELECT: &[Prim] = &[Dashes(&[
    (12.0, 4.0),
    (17.6, 6.3),
    (20.0, 12.0),
    (17.6, 17.6),
    (12.0, 20.0),
    (6.3, 17.6),
    (4.0, 12.0),
    (6.3, 6.3),
])];
/// A line through points with handles.
pub const WORK: &[Prim] = &[
    Line(&[
        (5.0, 17.0),
        (8.0, 9.0),
        (12.0, 7.0),
        (16.0, 9.0),
        (19.0, 17.0),
    ]),
    Dot(5.0, 17.0, 1.9),
    Dot(12.0, 7.0, 1.9),
    Dot(19.0, 17.0, 1.9),
];
