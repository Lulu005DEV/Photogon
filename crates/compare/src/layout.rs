//! Where the letters of a text stand. Most reference files use fonts that
//! may not be passed on, but there are free ones made with the same widths.
//! With those the letters look a little different and still have to stand in
//! the same places, so what is compared is where every line of them begins
//! and ends.

use photogon_core::doc::{Document, Layer, LayerKind, TextSpec};
use photogon_core::text::FontLibrary;
use photogon_core::transform::refresh;
use photogon_core::{IRect, LayerId};

/// A font by its PostScript name, and the family with the same widths.
const STAND_INS: [(&str, &str); 6] = [
    ("Arial", "Liberation Sans"),
    ("TimesNewRoman", "Liberation Serif"),
    ("CourierNew", "Liberation Mono"),
    ("Georgia", "Gelasio"),
    ("Calibri", "Carlito"),
    ("Cambria", "Caladea"),
];

/// A text layer against Photoshop's.
pub struct Placed {
    pub layer: String,
    /// Lines of ink in Photoshop's and in Photogon's.
    pub lines: (usize, usize),
    /// The farthest that the left end, right end, top or bottom of a line is
    /// from where Photoshop has it, in pixels.
    pub off: [i32; 4],
}

/// The family and its bold and italic for a missing font.
fn stand_in(name: &str, fonts: &FontLibrary) -> Option<(String, bool, bool)> {
    let (_, family) = STAND_INS.iter().find(|(own, _)| name.starts_with(own))?;
    let has = |word| name.contains(word);
    fonts
        .has_family(family)
        .then(|| ((*family).to_owned(), has("Bold"), has("Italic")))
}

/// The style by its name, so that Bold and Italic stay drawn ones where the
/// file has them drawn.
fn face(bold: bool, italic: bool) -> &'static str {
    match (bold, italic) {
        (false, false) => "Regular",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (true, true) => "Bold Italic",
    }
}

/// The same text in fonts of the same widths; `None` if there is none for one
/// of them.
fn replaced(spec: &TextSpec, fonts: &FontLibrary) -> Option<TextSpec> {
    let mut out = spec.clone();
    let mut any = false;
    if !fonts.has_family(&spec.family) {
        let (family, bold, italic) = stand_in(&spec.family, fonts)?;
        out.face = face(bold, italic).to_owned();
        out.family = family;
        any = true;
    }
    for run in &mut out.runs {
        let s = &mut run.style;
        let Some(name) = s.family.as_ref().filter(|n| !fonts.has_family(n)) else {
            continue;
        };
        let (family, bold, italic) = stand_in(name, fonts)?;
        s.face = Some(face(bold, italic).to_owned());
        s.family = Some(family);
        any = true;
    }
    any.then_some(out)
}

/// The boxes of the lines of ink, from top to bottom.
fn lines(layer: &Layer) -> Vec<IRect> {
    let area = layer.own_box();
    let ink = layer.pixels.read_inks(area);
    let wide = area.w.max(1) as usize;
    let mut out: Vec<IRect> = Vec::new();
    let mut open = false;
    for (row, y) in ink.chunks(wide).zip(area.y..) {
        // Fainter ink is the edge of a letter, where fonts differ.
        let solid = |p: &photogon_core::tile::InkPx| p[3] > 0.4;
        let ends = (row.iter().position(solid), row.iter().rposition(solid));
        let (Some(a), Some(b)) = ends else {
            open = false;
            continue;
        };
        let here = IRect::from_corners(area.x + a as i32, y, area.x + b as i32 + 1, y + 1);
        match out.last_mut().filter(|_| open) {
            Some(line) => *line = line.union(here),
            None => out.push(here),
        }
        open = true;
    }
    out
}

fn compared(name: &str, theirs: &[IRect], ours: &[IRect]) -> Placed {
    let mut off = [0; 4];
    let whole = |all: &[IRect]| all.iter().fold(IRect::EMPTY, |a, b| a.union(*b));
    // A different number of lines leaves only the whole to compare.
    let pairs = if theirs.len() == ours.len() {
        theirs.iter().copied().zip(ours.iter().copied()).collect()
    } else {
        vec![(whole(theirs), whole(ours))]
    };
    for (a, b) in pairs {
        let far = [
            b.x - a.x,
            b.right() - a.right(),
            b.y - a.y,
            b.bottom() - a.bottom(),
        ];
        for (most, far) in off.iter_mut().zip(far) {
            if far.abs() > i32::abs(*most) {
                *most = far;
            }
        }
    }
    Placed {
        layer: name.to_owned(),
        lines: (theirs.len(), ours.len()),
        off,
    }
}

/// Every text layer in a font with a stand-in, set again in that.
pub fn check(doc: &Document, fonts: &mut FontLibrary) -> Vec<Placed> {
    let mut out = Vec::new();
    let texts = doc.layers().filter_map(|l| match &l.props.kind {
        LayerKind::Text(spec) if l.props.visible => Some((l.id, spec.as_ref().clone())),
        _ => None,
    });
    let texts: Vec<(LayerId, TextSpec)> = texts.collect();
    for (id, spec) in texts {
        let Some(new) = replaced(&spec, fonts) else {
            continue;
        };
        let mut again = doc.clone();
        let Some(layer) = again.layer_mut(id) else {
            continue;
        };
        let (name, theirs) = (layer.props.name.clone(), lines(layer));
        layer.props.kind = LayerKind::Text(Box::new(new));
        refresh(&mut again, id, fonts);
        let ours = again.layer(id).map(lines).unwrap_or_default();
        out.push(compared(&name, &theirs, &ours));
    }
    out
}
