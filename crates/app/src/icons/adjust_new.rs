//! Pictures of the adjustments added in 0.3 Phase 16.

use super::Prim::{self, Dot, Line, Loop, Ring};
use super::adjust::BOX;
use crate::commands::Command as C;

pub(super) fn picture(command: C) -> Option<&'static [Prim]> {
    Some(match command {
        // A lamp with its rays.
        C::Light => &[
            Ring(12.0, 9.5, 5.0),
            Line(&[(9.8, 14.0), (9.8, 17.5), (14.2, 17.5), (14.2, 14.0)]),
            Line(&[(10.5, 20.5), (13.5, 20.5)]),
            Line(&[(12.0, 1.5), (12.0, 3.0)]),
            Line(&[(3.5, 9.5), (5.0, 9.5)]),
            Line(&[(19.0, 9.5), (20.5, 9.5)]),
            Line(&[(6.0, 3.5), (7.2, 4.7)]),
            Line(&[(18.0, 3.5), (16.8, 4.7)]),
        ],
        // A thermometer beside a drop of color.
        C::ColorAndVibrance => &[
            Line(&[
                (6.0, 13.5),
                (6.0, 4.5),
                (8.0, 3.0),
                (10.0, 4.5),
                (10.0, 13.5),
            ]),
            Dot(8.0, 17.0, 3.8),
            Line(&[(8.0, 8.0), (8.0, 15.0)]),
            Loop(&[
                (17.0, 7.0),
                (20.5, 13.0),
                (19.5, 16.5),
                (17.0, 17.5),
                (14.5, 16.5),
                (13.5, 13.0),
            ]),
        ],
        // Hills that come out of the haze.
        C::ClarityDehaze => &[
            BOX,
            Line(&[
                (3.0, 18.0),
                (9.0, 9.0),
                (13.0, 15.0),
                (16.0, 11.0),
                (21.0, 18.0),
            ]),
            Line(&[(5.0, 6.5), (11.0, 6.5)]),
            Line(&[(13.5, 6.5), (19.0, 6.5)]),
        ],
        C::GrainLayer => &[
            BOX,
            Dot(7.0, 7.5, 1.2),
            Dot(13.0, 6.5, 0.9),
            Dot(17.5, 9.0, 1.3),
            Dot(9.5, 12.0, 0.9),
            Dot(14.0, 13.5, 1.3),
            Dot(6.5, 16.5, 1.3),
            Dot(11.5, 18.0, 1.0),
            Dot(18.0, 17.0, 1.0),
        ],
        _ => return None,
    })
}
