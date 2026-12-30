//! Reading the names of the installed faces out of their files.

use cosmic_text::fontdb;
use ttf_parser::{Face, Tag, name_id};

use super::faces::{FaceName, Rules};

fn weight_name(weight: u16) -> &'static str {
    match weight {
        0..=149 => "Thin",
        150..=249 => "ExtraLight",
        250..=349 => "Light",
        350..=449 => "Regular",
        450..=549 => "Medium",
        550..=649 => "SemiBold",
        650..=749 => "Bold",
        750..=849 => "ExtraBold",
        _ => "Black",
    }
}

/// A style name for a font that does not say it itself.
fn described(weight: u16, italic: bool) -> String {
    match (weight_name(weight), italic) {
        ("Regular", true) => "Italic".into(),
        (w, true) => format!("{w} Italic"),
        (w, false) => w.into(),
    }
}

/// The style name written in the font, in English when it has one.
fn style_name(face: &Face) -> Option<String> {
    [name_id::TYPOGRAPHIC_SUBFAMILY, name_id::SUBFAMILY]
        .into_iter()
        .find_map(|id| {
            let of_id = || face.names().into_iter().filter(|n| n.name_id == id);
            let english = of_id()
                .filter(|n| n.is_unicode() && n.language_id == 0x0409)
                .find_map(|n| n.to_string());
            english.or_else(|| of_id().find_map(|n| n.to_string()))
        })
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty())
}

/// The weights a variable font can be set to, in hundreds.
fn weights(face: &Face) -> Vec<u16> {
    let axis = face
        .variation_axes()
        .into_iter()
        .find(|a| a.tag == Tag::from_bytes(b"wght"));
    let Some(axis) = axis else {
        return Vec::new();
    };
    (1..=9)
        .map(|n| n * 100)
        .filter(|&w| (axis.min_value..=axis.max_value).contains(&f32::from(w)))
        .collect()
}

/// What the PostScript names of a variable font's weights begin with.
fn prefix(face: &Face) -> Option<String> {
    // Adobe Technical Note 5902: a name of its own (25), or else the family's
    // letters and digits.
    const OWN: u16 = 25;
    let read = |id: u16| {
        let mut all = face.names().into_iter().filter(|n| n.name_id == id);
        all.find_map(|n| n.to_string())
    };
    let family = || read(name_id::TYPOGRAPHIC_FAMILY).or_else(|| read(name_id::FAMILY));
    read(OWN).or_else(family).map(|n| letters(&n))
}

fn letters(name: &str) -> String {
    name.chars().filter(char::is_ascii_alphanumeric).collect()
}

/// The height of a "d", that of a capital and how deep letters go, in ten
/// thousandths of the size. Fonts without a "d" (Chinese, Japanese...) say
/// how tall their letters are.
fn heights(face: &Face) -> [u16; 3] {
    let units = f32::from(face.units_per_em().max(1));
    let part = |v: i16| (f32::from(v) / units * 10_000.0).clamp(0.0, 20_000.0) as u16;
    let top = |c| {
        let glyph = face.glyph_index(c)?;
        Some(face.glyph_bounding_box(glyph)?.y_max)
    };
    let tall = top('d').unwrap_or_else(|| face.ascender());
    let capital = top('H').or(face.capital_height()).unwrap_or(tall);
    let deep = face.global_bounding_box().y_min.saturating_neg();
    [part(tall), part(capital), part(deep)]
}

fn rules(face: &Face) -> Rules {
    let units = f32::from(face.units_per_em().max(1));
    let part = |v: i16| (f32::from(v) / units * 10_000.0).clamp(-9999.0, 9999.0) as i16;
    let usual = Rules::default();
    let under = face.underline_metrics();
    let thick = under.map(|m| part(m.thickness).unsigned_abs());
    Rules {
        thick: thick.filter(|t| *t > 0).unwrap_or(usual.thick),
        under: under.map_or(usual.under, |m| -part(m.position)),
        through: face
            .strikeout_metrics()
            .map_or(usual.through, |m| part(m.position)),
    }
}

fn has_feature(face: &Face, tag: &[u8; 4]) -> bool {
    let table = face.tables().gsub;
    table.is_some_and(|t| t.features.find(Tag::from_bytes(tag)).is_some())
}

/// Every face of `db`.
pub(super) fn list(db: &fontdb::Database) -> Vec<FaceName> {
    let mut out = Vec::new();
    for info in db.faces() {
        let Some(family) = info.families.first().map(|f| f.0.clone()) else {
            continue;
        };
        let read = db.with_face_data(info.id, |data, index| {
            let face = Face::parse(data, index).ok()?;
            let small_caps = has_feature(&face, b"smcp");
            let facts = (small_caps, heights(&face), rules(&face));
            Some((style_name(&face), weights(&face), prefix(&face), facts))
        });
        let (named, weights, prefix, (small_caps, [ascent, capital, depth], rules)) =
            read.flatten().unwrap_or_default();
        let italic = info.style != fontdb::Style::Normal;
        let base = FaceName {
            family,
            postscript: info.post_script_name.clone(),
            style: named.unwrap_or_else(|| described(info.weight.0, italic)),
            weight: info.weight.0,
            stretch: info.stretch.to_number(),
            italic,
            oblique: info.style == fontdb::Style::Oblique,
            small_caps,
            ascent,
            capital,
            depth,
            rules,
        };
        // The font's own weight comes twice: as the others are named, and
        // last by the name the font gives itself.
        for w in weights {
            let own = w == base.weight;
            let style = described(w, italic);
            let first = prefix.as_deref().unwrap_or(&base.family);
            out.push(FaceName {
                postscript: format!("{first}-{}", letters(&style)),
                style: if own { base.style.clone() } else { style },
                weight: w,
                ..base.clone()
            });
        }
        out.push(base);
    }
    out
}
