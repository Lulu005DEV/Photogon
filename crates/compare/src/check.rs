//! One reference file: Photoshop's picture of it against Photogon's.

use std::path::Path;

use photogon_core::composite::render_whole;
use photogon_core::io::psd::{self, Stored};
use photogon_core::text::FontLibrary;
use photogon_core::tile::InkPx;
use photogon_core::{Depth, Document};

use crate::layout::{self, Placed};
use crate::look::Kind;
use crate::measure::{Measure, laid};
use crate::redraw::redraw;

pub struct Checked {
    pub writer: String,
    pub size: (u32, u32),
    pub kind: Kind,
    pub depth: Depth,
    /// The file as it opens.
    pub opens: Measure,
    /// With its text, shapes and smart objects drawn again by Photogon, if it
    /// has any; or why that could not be done.
    pub redrawn: Option<Result<Measure, String>>,
    /// Texts in fonts that have a stand-in here.
    pub placed: Vec<Placed>,
    pub warnings: Vec<String>,
    pub pictures: Pictures,
}

/// How the pictures look on a screen, for whoever wants to see.
pub struct Pictures {
    pub theirs: Vec<[f32; 4]>,
    pub opens: Vec<[f32; 4]>,
    pub redrawn: Option<Vec<[f32; 4]>>,
}

/// Why a file is no reference.
fn unfit(stored: &Stored) -> Option<&'static str> {
    if !stored.writer.starts_with("Adobe Photoshop") {
        Some("not written by Photoshop")
    } else if !stored.real {
        Some("saved without its flattened picture")
    } else if !stored.layered {
        Some("has no layers, so there is nothing to draw")
    } else if stored.pixels.is_none() {
        Some("its flattened picture is of a kind not compared")
    } else {
        None
    }
}

/// The document as Photogon draws it, in its own values and rounded as its
/// depth has it.
fn drawn(doc: &Document) -> Vec<InkPx> {
    let mut px = render_whole(doc, doc.canvas());
    if doc.depth == Depth::Eight {
        let round = |v: &mut f32| *v = (*v * 255.0).round() / 255.0;
        px.iter_mut().flatten().for_each(round);
    }
    px
}

/// `Err` holds why the file was left out.
pub fn check(path: &Path, fonts: &mut FontLibrary) -> Result<Checked, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let stored = psd::stored(&bytes).ok_or("not a PSD file")?;
    if let Some(why) = unfit(&stored) {
        return Err(why.to_owned());
    }
    let pixels = stored.pixels.as_ref().ok_or("no picture")?;
    let loaded = psd::from_bytes(&bytes).map_err(|e| format!("DID NOT OPEN: {e}"))?;
    let mut doc = loaded.doc;
    let (own, kind, canvas) = (doc.own(), Kind::of(&doc), doc.canvas());
    let theirs = pixels.read_inks(canvas);
    let shown = |px: &[InkPx]| {
        let flat: Vec<InkPx> = px.iter().map(|&p| kind.over_white(p)).collect();
        own.shown_inks(&flat)
    };
    let measure = |mine: &[InkPx]| Measure::new(kind, &theirs, mine, stored.over_white);

    let mine = drawn(&doc);
    let opens = measure(&mine);
    let solid: Vec<InkPx> = theirs
        .iter()
        .map(|&p| laid(kind, p, stored.over_white))
        .collect();
    let mut pictures = Pictures {
        theirs: shown(&solid),
        opens: shown(&mine),
        redrawn: None,
    };
    let placed = layout::check(&doc, fonts);
    let redrawn = match redraw(&mut doc, fonts) {
        Ok(false) => None,
        Err(why) => Some(Err(why)),
        Ok(true) => {
            let mine = drawn(&doc);
            pictures.redrawn = Some(shown(&mine));
            Some(Ok(measure(&mine)))
        }
    };
    Ok(Checked {
        writer: stored.writer,
        size: (doc.width, doc.height),
        kind,
        depth: doc.depth,
        opens,
        redrawn,
        placed,
        warnings: loaded.warnings,
        pictures,
    })
}
