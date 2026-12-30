//! Turning characters into glyphs with cosmic-text, a stretch at a time.

use std::ops::Range;

use cosmic_text::{
    Attrs, Buffer, CacheKeyFlags, Family, FeatureTag, FontFeatures, FontSystem, Metrics, Shaping,
    Style, Weight, fontdb::Stretch,
};

use super::embolden::WIDER;
use super::layout::Raw;
use super::style::{Resolved, Styled};

fn stretch(number: u16) -> Stretch {
    match number {
        1 => Stretch::UltraCondensed,
        2 => Stretch::ExtraCondensed,
        3 => Stretch::Condensed,
        4 => Stretch::SemiCondensed,
        6 => Stretch::SemiExpanded,
        7 => Stretch::Expanded,
        8 => Stretch::ExtraExpanded,
        9 => Stretch::UltraExpanded,
        _ => Stretch::Normal,
    }
}

fn attrs(r: &Resolved, index: usize) -> Attrs<'_> {
    let face = r.face.as_ref().map(|c| &c.face);
    let mut a = Attrs::new()
        .family(face.map_or(Family::SansSerif, |f| Family::Name(&f.family)))
        .weight(face.map_or(Weight::NORMAL, |f| Weight(f.weight)))
        .stretch(face.map_or(Stretch::Normal, |f| stretch(f.stretch)))
        .style(match face {
            Some(f) if f.oblique => Style::Oblique,
            Some(f) if f.italic => Style::Italic,
            _ => Style::Normal,
        })
        // Hinting would distort glyphs once they are scaled or rotated.
        .cache_key_flags(CacheKeyFlags::DISABLE_HINTING)
        .metrics(Metrics::new(r.size, r.size))
        .metadata(index);
    if r.tracking != 0.0 {
        a = a.letter_spacing(r.tracking / 1000.0);
    }
    let mut features = FontFeatures::new();
    for tag in &r.features {
        let (on, name) = tag
            .strip_prefix('-')
            .map_or((true, tag.as_str()), |t| (false, t));
        if let Ok(bytes) = <[u8; 4]>::try_from(name.as_bytes()) {
            features.set(FeatureTag::new(&bytes), u32::from(on));
        }
    }
    a.font_features(features)
}

/// Whether the character belongs to a script written from right to left.
fn leftward(c: char) -> bool {
    matches!(u32::from(c), 0x590..=0x8FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

/// Shapes characters `range` of `styled` as a single unwrapped line.
pub(super) fn shape(system: &mut FontSystem, styled: &Styled, range: Range<usize>) -> Vec<Raw> {
    // The features of the first letter would hold for all that have its font,
    // so each stretch with features of its own goes separately. Photoshop
    // does not kern across such a border either.
    if styled.chars[range.clone()].iter().any(|&c| leftward(c)) {
        return shape_together(system, styled, range);
    }
    let features = |at: usize| &styled.palette[styled.index[at]].features;
    let mut out = Vec::new();
    let mut from = range.start;
    for at in range.clone().skip(1) {
        if features(at) != features(at - 1) {
            out.extend(shape_together(system, styled, from..at));
            from = at;
        }
    }
    out.extend(shape_together(system, styled, from..range.end));
    out
}

/// A hyphen in each of the settings the text has.
pub(super) fn hyphens(system: &mut FontSystem, styled: &Styled) -> Vec<Option<Raw>> {
    let one = |at: usize| {
        let mark = Styled {
            chars: vec!['-'],
            index: vec![at],
            palette: styled.palette.clone(),
            hyphens: Vec::new(),
        };
        shape_together(system, &mark, 0..1).into_iter().next()
    };
    (0..styled.palette.len()).map(one).collect()
}

fn shape_together(system: &mut FontSystem, styled: &Styled, range: Range<usize>) -> Vec<Raw> {
    let mut parts: Vec<(String, usize)> = Vec::new();
    for at in range.clone() {
        let style = styled.index[at];
        match parts.last_mut() {
            Some((text, s)) if *s == style => text.push(styled.chars[at]),
            _ => parts.push((styled.chars[at].to_string(), style)),
        }
    }
    let first = styled
        .palette
        .get(styled.index.get(range.start).copied().unwrap_or(0));
    let size = first.map_or(16.0, |r| r.size);
    let mut buffer = Buffer::new(system, Metrics::new(size, size));
    buffer.set_size(None, None);
    let spans = parts
        .iter()
        .map(|(t, s)| (t.as_str(), attrs(&styled.palette[*s], *s)));
    buffer.set_rich_text(spans, &Attrs::new(), Shaping::Advanced, None);
    buffer.shape_until_scroll(system, false);
    let text: String = parts.iter().map(|(t, _)| t.as_str()).collect();
    let mut starts: Vec<usize> = text.char_indices().map(|(b, _)| b).collect();
    starts.push(text.len());
    let to_char = |byte: usize| starts.partition_point(|&b| b < byte).min(starts.len() - 1);
    let mut raws = Vec::new();
    for run in buffer.layout_runs() {
        for g in run.glyphs {
            let style = &styled.palette[g.metadata];
            let bold = style.face.as_ref().is_some_and(|f| f.faux_bold);
            raws.push(Raw {
                key: g.physical((0.0, 0.0), 1.0).cache_key,
                advance: g.w + if bold { WIDER * style.size } else { 0.0 },
                dy: g.y - g.font_size * g.y_offset,
                style: g.metadata,
                chars: range.start + to_char(g.start)..range.start + to_char(g.end),
            });
        }
    }
    raws
}
