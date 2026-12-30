//! The second half of the table in `filter_table.rs`.

use super::filter_table::How::{Percent, Pick, Pixels, Whole};
use super::filter_table::{Known, known, letters, slot};
use crate::filter::fx::FxKind as K;

/// The rest of the menu.
pub static MORE: &[Known] = &[
    known(K::Despeckle, "Despeckle", letters(b"Dspc"), "", &[]),
    known(
        K::DustScratches,
        "Dust & Scratches",
        letters(b"DstS"),
        "DstS",
        &[slot("Rds ", 0, Whole), slot("Thsh", 1, Whole)],
    ),
    known(
        K::ColourHalftone,
        "Color Halftone",
        letters(b"ClrH"),
        "ClrH",
        &[
            slot("Rds ", 0, Whole),
            slot("Ang1", 2, Whole),
            slot("Ang2", 3, Whole),
            slot("Ang3", 4, Whole),
            slot("Ang4", 5, Whole),
        ],
    ),
    known(
        K::Crystallize,
        "Crystallize",
        letters(b"Crst"),
        "Crst",
        &[slot("ClSz", 0, Whole), slot("FlRs", 1, Whole)],
    ),
    known(
        K::Pointillize,
        "Pointillize",
        letters(b"Pntl"),
        "Pntl",
        &[slot("ClSz", 0, Whole), slot("FlRs", 2, Whole)],
    ),
    known(K::Facet, "Facet", letters(b"Fct "), "", &[]),
    known(K::Fragment, "Fragment", letters(b"Frgm"), "", &[]),
    known(
        K::Mezzotint,
        "Mezzotint",
        letters(b"Mztn"),
        "Mztn",
        &[
            slot(
                "MztT",
                0,
                Pick(
                    "MztT",
                    &[
                        "FnDt", "MdmD", "GrnD", "CrsD", "ShrL", "MdmL", "LngL", "ShSt", "MdmS",
                        "LngS",
                    ],
                ),
            ),
            slot("FlRs", 1, Whole),
        ],
    ),
    known(
        K::LensFlare,
        "Lens Flare",
        letters(b"LnsF"),
        "LnsF",
        &[
            slot("Brgh", 0, Whole),
            slot("Lns ", 3, Pick("Lns ", &["Zm  ", "Nkn ", "Nkn1", "PnVs"])),
        ],
    ),
    known(K::SharpenEdges, "Sharpen Edges", letters(b"ShrE"), "", &[]),
    known(K::SharpenMore, "Sharpen More", letters(b"ShrM"), "", &[]),
    known(
        K::Diffuse,
        "Diffuse",
        letters(b"Dfs "),
        "Dfs ",
        &[
            slot(
                "Md  ",
                0,
                Pick("DfsM", &["Nrml", "DrkO", "LghO", "anisotropic"]),
            ),
            slot("FlRs", 1, Whole),
        ],
    ),
    known(
        K::Extrude,
        "Extrude",
        letters(b"Extr"),
        "Extr",
        &[slot("ExtS", 0, Whole), slot("ExtD", 1, Whole)],
    ),
    known(K::Solarize, "Solarize", letters(b"Slrz"), "", &[]),
    known(
        K::Tiles,
        "Tiles",
        letters(b"Tls "),
        "Tls ",
        &[
            slot("TlNm", 0, Whole),
            slot("TlOf", 1, Whole),
            slot("FlCl", 2, Pick("FlCl", &["FlBc", "FlFr", "FlIn", "FlSm"])),
            slot("FlRs", 3, Whole),
        ],
    ),
    known(
        K::TraceContour,
        "Trace Contour",
        letters(b"TrcC"),
        "TrcC",
        &[
            slot("Lvl ", 0, Whole),
            slot("Edg ", 1, Pick("CntE", &["Lwr ", "Upr "])),
        ],
    ),
    known(
        K::Wind,
        "Wind",
        letters(b"Wnd "),
        "Wnd ",
        &[
            slot("WndM", 0, Pick("WndM", &["Wnd ", "Blst", "Stgr"])),
            slot("Drct", 1, Pick("Drct", &["Rght", "Left"])),
        ],
    ),
    known(
        K::Fibres,
        "Fibers",
        letters(b"Fbrs"),
        "Fbrs",
        &[
            slot("Vrnc", 6, Whole),
            slot("Strg", 7, Whole),
            slot("RndS", 8, Whole),
        ],
    ),
    known(
        K::Clouds,
        "Clouds",
        letters(b"Clds"),
        "Clds",
        &[slot("FlRs", 8, Whole)],
    ),
    known(
        K::DifferenceClouds,
        "Difference Clouds",
        letters(b"DfrC"),
        "DfrC",
        &[slot("FlRs", 8, Whole)],
    ),
    known(
        K::Maximum,
        "Maximum",
        letters(b"Mxm "),
        "Mxm ",
        &[slot("Rds ", 0, Pixels)],
    ),
    known(
        K::Minimum,
        "Minimum",
        letters(b"Mnm "),
        "Mnm ",
        &[slot("Rds ", 0, Pixels)],
    ),
    known(
        K::Offset,
        "Offset",
        letters(b"Ofst"),
        "Ofst",
        &[
            slot("Hrzn", 0, Whole),
            slot("Vrtc", 1, Whole),
            slot("Fl  ", 2, Pick("FlMd", &["Bckg", "Rpt ", "Wrp "])),
        ],
    ),
    known(
        K::Custom,
        "Custom",
        letters(b"Cstm"),
        "Cstm",
        &[slot("Scl ", 25, Whole), slot("Ofst", 26, Whole)],
    ),
    known(
        K::SmartSharpen,
        "Smart Sharpen",
        698,
        "smartSharpen",
        &[
            slot("Amnt", 0, Percent),
            slot("Rds ", 1, Pixels),
            slot("Angl", 3, Whole),
            slot("blur", 2, Pick("blurType", &["GsnB", "lensBlur", "MtnB"])),
            slot("noiseReduction", 4, Percent),
        ],
    ),
    known(
        K::ShadowsHighlights,
        "Shado&ws/Highlights",
        781,
        "adaptCorrect",
        &[
            slot("BlcC", 8, super::filter_table::How::Number),
            slot("WhtC", 9, super::filter_table::How::Number),
            slot("Cntr", 7, Whole),
            slot("ClrC", 6, Whole),
        ],
    ),
    known(
        K::HsbHsl,
        "HSB/HSL",
        letters(b"HsbP"),
        "HsbP",
        &[
            slot("Inpt", 0, Pick("ClrS", &["RGBC", "HSBl", "HSLC"])),
            slot("Otpt", 1, Pick("ClrS", &["RGBC", "HSBl", "HSLC"])),
        ],
    ),
];
