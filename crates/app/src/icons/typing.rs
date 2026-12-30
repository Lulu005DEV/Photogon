//! Small original pictures for the Type tool's options bar and panels.

use super::Prim::{self, Line, Loop};

const TOP: Prim = Line(&[(4.0, 6.0), (20.0, 6.0)]);
const SECOND: Prim = Line(&[(4.0, 10.0), (20.0, 10.0)]);
const THIRD: Prim = Line(&[(4.0, 14.0), (20.0, 14.0)]);

pub const LEFT: &[Prim] = &[
    TOP,
    Line(&[(4.0, 10.0), (14.0, 10.0)]),
    THIRD,
    Line(&[(4.0, 18.0), (12.0, 18.0)]),
];
pub const CENTER: &[Prim] = &[
    TOP,
    Line(&[(7.0, 10.0), (17.0, 10.0)]),
    THIRD,
    Line(&[(8.0, 18.0), (16.0, 18.0)]),
];
pub const RIGHT: &[Prim] = &[
    TOP,
    Line(&[(10.0, 10.0), (20.0, 10.0)]),
    THIRD,
    Line(&[(12.0, 18.0), (20.0, 18.0)]),
];
pub const JUSTIFY_LEFT: &[Prim] = &[TOP, SECOND, THIRD, Line(&[(4.0, 18.0), (12.0, 18.0)])];
pub const JUSTIFY_CENTER: &[Prim] = &[TOP, SECOND, THIRD, Line(&[(8.0, 18.0), (16.0, 18.0)])];
pub const JUSTIFY_RIGHT: &[Prim] = &[TOP, SECOND, THIRD, Line(&[(12.0, 18.0), (20.0, 18.0)])];
pub const JUSTIFY_ALL: &[Prim] = &[TOP, SECOND, THIRD, Line(&[(4.0, 18.0), (20.0, 18.0)])];

/// A letter standing on a bent baseline.
pub const WARP: &[Prim] = &[
    Line(&[(7.0, 5.0), (17.0, 5.0)]),
    Line(&[(12.0, 5.0), (12.0, 14.0)]),
    Line(&[
        (3.0, 20.0),
        (7.0, 17.4),
        (12.0, 16.5),
        (17.0, 17.4),
        (21.0, 20.0),
    ]),
];
/// A letter and an arrow pointing down.
pub const ORIENTATION: &[Prim] = &[
    Line(&[(3.0, 6.0), (13.0, 6.0)]),
    Line(&[(8.0, 6.0), (8.0, 18.0)]),
    Line(&[(18.0, 5.0), (18.0, 19.0)]),
    Line(&[(15.0, 16.0), (18.0, 19.0), (21.0, 16.0)]),
];
/// A panel with a letter in it.
pub const PANEL: &[Prim] = &[
    Loop(&[(3.0, 4.0), (21.0, 4.0), (21.0, 20.0), (3.0, 20.0)]),
    Line(&[(3.0, 8.0), (21.0, 8.0)]),
    Line(&[(6.0, 17.5), (9.0, 10.5), (12.0, 17.5)]),
    Line(&[(7.0, 15.0), (11.0, 15.0)]),
    Line(&[(14.5, 12.0), (18.5, 12.0)]),
    Line(&[(14.5, 16.0), (18.5, 16.0)]),
];
