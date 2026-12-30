//! The settings in force at every character of a text layer: the layer's own
//! settings with the style runs laid over them.

use super::faces::Choice;
use crate::color::Rgba8;
use crate::doc::{AutoKern, Caps, Script, TextSpec};

/// Superscript and subscript are drawn at this fraction of the size...
pub const SCRIPT_SIZE: f32 = 0.583;
/// ...and moved by this fraction of the size.
pub const SCRIPT_SHIFT: f32 = 0.333;
/// Size of the capitals that stand in for lower case under Small Caps in a
/// font without small capitals.
pub const SMALL_CAPS: f32 = 0.7;

#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    /// The size the glyphs are drawn at.
    pub size: f32,
    /// The size the line spacing follows.
    pub nominal: f32,
    pub color: Rgba8,
    /// The installed face; `None` when there is no such family at all.
    pub face: Option<Choice>,
    pub tracking: f32,
    pub kerning: f32,
    /// Spaced by the shapes of the letters.
    pub optical: bool,
    /// Pixels from the line above, or 0 for the layer's spacing.
    pub leading: f32,
    /// Pixels the glyphs are raised by.
    pub baseline: f32,
    pub h_scale: f32,
    pub v_scale: f32,
    pub underline: bool,
    pub strike: bool,
    pub features: Vec<String>,
}

/// Every character with the index of its settings in `palette`.
pub struct Styled {
    pub chars: Vec<char>,
    pub index: Vec<usize>,
    pub palette: Vec<Resolved>,
    /// A hyphen in each setting, if words may be split.
    pub hyphens: Vec<Option<super::layout::Raw>>,
}

fn upper(c: char) -> char {
    let mut up = c.to_uppercase();
    match (up.next(), up.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}

/// `pick` finds the installed face for a family, a style, bold and italic.
pub fn resolve(spec: &TextSpec, pick: &dyn Fn(&str, &str, bool, bool) -> Option<Choice>) -> Styled {
    let total = spec.char_count();
    let mut out = Styled {
        chars: Vec::with_capacity(total),
        index: Vec::with_capacity(total),
        palette: Vec::new(),
        hyphens: Vec::new(),
    };
    let mut runs = spec
        .runs
        .iter()
        .flat_map(|r| std::iter::repeat_n(&r.style, r.len));
    let plain = crate::doc::CharStyle::default();
    for c in spec.text.chars() {
        let style = runs.next().unwrap_or(&plain);
        let nominal = style.size.unwrap_or(spec.size).clamp(1.0, 4000.0);
        let caps = style.caps.unwrap_or_default();
        let (mut size, mut shift) = (nominal, style.baseline.unwrap_or(0.0));
        match style.script.unwrap_or_default() {
            Script::Normal => {}
            Script::Super => (size, shift) = (size * SCRIPT_SIZE, shift + nominal * SCRIPT_SHIFT),
            Script::Sub => (size, shift) = (size * SCRIPT_SIZE, shift - nominal * SCRIPT_SHIFT),
        }
        let family = style.family.as_deref().unwrap_or(&spec.family);
        // A family of its own does not take over the layer's style name.
        let own = style.face.as_deref();
        let face = own.unwrap_or(if style.family.is_some() {
            ""
        } else {
            &spec.face
        });
        let bold = style.bold.unwrap_or(spec.bold);
        let italic = style.italic.unwrap_or(spec.italic);
        let kern = style.auto_kern.unwrap_or_default();
        let mut features = style.features.clone().unwrap_or_default();
        let face = pick(family, face, bold, italic);
        let small = caps == Caps::Small && c.is_lowercase();
        let drawn = small && face.as_ref().is_some_and(|f| f.face.small_caps);
        let shown = match (caps, small && !drawn) {
            (Caps::All, _) | (_, true) => upper(c),
            _ => c,
        };
        if drawn {
            features.push("smcp".to_owned());
        } else if small {
            size *= SMALL_CAPS;
        }
        if kern != AutoKern::Metrics {
            features.push("-kern".to_owned());
        }
        let resolved = Resolved {
            size,
            nominal,
            color: style.color.unwrap_or(spec.color),
            face,
            tracking: style.tracking.unwrap_or(spec.tracking),
            kerning: style.kerning.unwrap_or(0.0),
            optical: kern == AutoKern::Optical,
            leading: style.leading.unwrap_or(0.0).max(0.0),
            baseline: shift,
            h_scale: style.h_scale.unwrap_or(1.0).clamp(0.05, 20.0),
            v_scale: style.v_scale.unwrap_or(1.0).clamp(0.05, 20.0),
            underline: style.underline.unwrap_or(false),
            strike: style.strike.unwrap_or(false),
            features,
        };
        let at = out.palette.iter().position(|p| *p == resolved);
        let at = at.unwrap_or_else(|| {
            out.palette.push(resolved);
            out.palette.len() - 1
        });
        out.chars.push(shown);
        out.index.push(at);
    }
    out
}
