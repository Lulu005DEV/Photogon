//! Photoshop's name, number and settings for each filter that Photogon has
//! too, as Photoshop's own files have them. Photogon keeps a filter's
//! settings as a row of numbers; a slot says which one goes where.

use super::filter_table_more::MORE;
use crate::filter::fx::FxKind as K;

/// How a number is written.
#[derive(Clone, Copy, Debug)]
pub enum How {
    Whole,
    Number,
    Pixels,
    Percent,
    /// One of these names, by its place in the list.
    Pick(&'static str, &'static [&'static str]),
}

#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub key: &'static str,
    pub at: usize,
    pub how: How,
}

pub struct Known {
    pub kind: K,
    pub name: &'static str,
    pub id: i32,
    /// Empty for a filter without settings.
    pub class: &'static str,
    pub slots: &'static [Slot],
}

pub(super) const fn slot(key: &'static str, at: usize, how: How) -> Slot {
    Slot { key, at, how }
}

pub(super) const fn letters(l: &[u8; 4]) -> i32 {
    i32::from_be_bytes(*l)
}

pub(super) const fn known(
    kind: K,
    name: &'static str,
    id: i32,
    class: &'static str,
    slots: &'static [Slot],
) -> Known {
    Known {
        kind,
        name,
        id,
        class,
        slots,
    }
}

/// The entry for a filter.
pub fn known_as(kind: K) -> Option<&'static Known> {
    all().find(|k| k.kind == kind)
}

pub fn all() -> impl Iterator<Item = &'static Known> {
    SOFT.iter().chain(MORE)
}

use How::{Number, Pick, Pixels, Whole};

/// Blurs and distortions.
pub static SOFT: &[Known] = &[
    known(K::Average, "Average", letters(b"Avrg"), "", &[]),
    known(K::Blur, "Blur", letters(b"Blr "), "", &[]),
    known(K::BlurMore, "Blur More", letters(b"BlrM"), "", &[]),
    known(
        K::RadialBlur,
        "Radial Blur",
        letters(b"RdlB"),
        "RdlB",
        &[
            slot("Amnt", 0, Whole),
            slot("BlrM", 1, Pick("BlrM", &["Spn ", "Zm  "])),
            slot("BlrQ", 4, Pick("BlrQ", &["Drft", "Gd  ", "Bst "])),
        ],
    ),
    known(
        K::SmartBlur,
        "Smart Blur",
        letters(b"SmrB"),
        "SmrB",
        &[
            slot("Rds ", 0, Number),
            slot("Thsh", 1, Number),
            slot("SmBM", 2, Pick("SmBM", &["SBMN", "SBME", "SBMO"])),
        ],
    ),
    known(
        K::SurfaceBlur,
        "Surface Blur",
        701,
        "surfaceBlur",
        &[slot("Rds ", 0, Pixels), slot("Thsh", 1, Whole)],
    ),
    known(
        K::Pinch,
        "Pinch",
        letters(b"Pnch"),
        "Pnch",
        &[slot("Amnt", 0, Whole)],
    ),
    known(
        K::PolarCoordinates,
        "Polar Coordinates",
        letters(b"Plr "),
        "Plr ",
        &[slot("Cnvr", 0, Pick("Cnvr", &["RctP", "PlrR"]))],
    ),
    known(
        K::Ripple,
        "Ripple",
        letters(b"Rple"),
        "Rple",
        &[
            slot("Amnt", 0, Whole),
            slot("RplS", 1, Pick("RplS", &["Sml ", "Mdm ", "Lrg "])),
        ],
    ),
    known(
        K::Spherize,
        "Spherize",
        letters(b"Sphr"),
        "Sphr",
        &[
            slot("Amnt", 0, Whole),
            slot("SphM", 1, Pick("SphM", &["Nrml", "HrzO", "VrtO"])),
        ],
    ),
    known(
        K::Twirl,
        "Twirl",
        letters(b"Twrl"),
        "Twrl",
        &[slot("Angl", 0, Whole)],
    ),
    known(
        K::Wave,
        "Wave",
        letters(b"Wave"),
        "Wave",
        &[
            slot("Wvtp", 7, Pick("Wvtp", &["WvSn", "WvTr", "WvSq"])),
            slot("NmbG", 0, Whole),
            slot("WLMn", 1, Whole),
            slot("WLMx", 2, Whole),
            slot("AmMn", 3, Whole),
            slot("AmMx", 4, Whole),
            slot("SclH", 5, Whole),
            slot("SclV", 6, Whole),
            slot("RndS", 8, Whole),
        ],
    ),
    known(
        K::ZigZag,
        "ZigZag",
        letters(b"ZgZg"),
        "ZgZg",
        &[
            slot("Amnt", 0, Whole),
            slot("NmbR", 1, Whole),
            slot("ZZTy", 2, Pick("ZZTy", &["PndR", "OtFr", "ArnC"])),
        ],
    ),
];
