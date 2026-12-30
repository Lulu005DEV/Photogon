//! Editable text from an opened PSD, when every font in it is installed and
//! nothing in it is a feature Photogon does not have.

use ag_psd::psd::{
    AntiAlias as Smoothing, Color, Font, Justification, LayerTextData, Orientation, ParagraphStyle,
    TextShapeType, TextStyle,
};

use super::Warnings;
use super::text_all_in::{Texts, normal_font};
use super::text_in_runs::{on_top, paragraphs, runs};
use super::text_out::ASCENT;
use super::text_warp;
use crate::doc::{AntiAlias, AutoKern, Caps, CharStyle, ParaStyle, Script, TextAlign, TextSpec};
use crate::text::names;

fn rgb(c: &Color) -> Option<[u8; 4]> {
    let byte = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    match c {
        Color::Rgb(c) => Some([byte(c.r), byte(c.g), byte(c.b), 255]),
        Color::Rgba(c) => Some([byte(c.r), byte(c.g), byte(c.b), 255]),
        Color::Frgb(c) => Some([
            byte(c.fr * 255.0),
            byte(c.fg * 255.0),
            byte(c.fb * 255.0),
            255,
        ]),
        _ => None,
    }
}

pub(super) fn align(j: Justification) -> TextAlign {
    match j {
        Justification::Left => TextAlign::Left,
        Justification::Center => TextAlign::Center,
        Justification::Right => TextAlign::Right,
        Justification::JustifyLeft => TextAlign::JustifyLeft,
        Justification::JustifyCenter => TextAlign::JustifyCenter,
        Justification::JustifyRight => TextAlign::JustifyRight,
        Justification::JustifyAll => TextAlign::JustifyAll,
    }
}

/// A family with its style name, bold and italic.
type Named = (String, (String, bool, bool));

/// Not the font of an empty place, which nobody is meant to see.
fn seen(font: &Font) -> bool {
    font.name != "AdobeInvisFont"
}

/// A font reference turned into a face. One that is not installed keeps the
/// name it has in the file, which is written back when the text is saved.
fn face(style: &TextStyle) -> Option<Named> {
    let font = style.font.as_ref().filter(|f| seen(f))?;
    let faux = |v: Option<bool>| v == Some(true);
    let (bold, italic) = (faux(style.faux_bold), faux(style.faux_italic));
    let Some(found) = names::from_postscript(&font.name) else {
        return Some((font.name.clone(), (String::new(), bold, italic)));
    };
    let settings = names::settings_of(&found, bold, italic);
    Some((found.family, settings))
}

/// Everything a run says, as a character style.
pub(super) fn char_style(s: &TextStyle) -> CharStyle {
    let mut c = CharStyle::default();
    if let Some((family, (style, bold, italic))) = face(s) {
        c.family = Some(family);
        c.face = Some(style);
        c.bold = Some(bold);
        c.italic = Some(italic);
    }
    c.size = s.font_size.map(|v| v as f32);
    c.color = s.fill_color.as_ref().and_then(rgb);
    c.tracking = s.tracking.map(|v| v as f32);
    c.kerning = s.kerning.filter(|&k| k != 0.0).map(|v| v as f32);
    c.auto_kern = (s.auto_kerning == Some(false)).then_some(AutoKern::Off);
    c.leading = s
        .leading
        .filter(|&l| s.auto_leading == Some(false) && l > 0.0)
        .map(|v| v as f32);
    c.baseline = s.baseline_shift.filter(|&b| b != 0.0).map(|v| v as f32);
    c.h_scale = s.horizontal_scale.filter(|&v| v != 1.0).map(|v| v as f32);
    c.v_scale = s.vertical_scale.filter(|&v| v != 1.0).map(|v| v as f32);
    c.caps = match s.font_caps {
        Some(1.0) => Some(Caps::Small),
        Some(2.0) => Some(Caps::All),
        _ => None,
    };
    c.script = match s.font_baseline {
        Some(1.0) => Some(Script::Super),
        Some(2.0) => Some(Script::Sub),
        _ => None,
    };
    c.underline = s.underline.filter(|&u| u);
    c.strike = s.strikethrough.filter(|&u| u);
    let mut features = Vec::new();
    if s.ligatures == Some(false) {
        features.push("-liga".to_owned());
    }
    if s.d_ligatures == Some(true) {
        features.push("dlig".to_owned());
    }
    c.features = (!features.is_empty()).then_some(features);
    c
}

pub(super) fn para(p: &ParagraphStyle) -> (Option<TextAlign>, ParaStyle) {
    let value = |v: Option<f64>| v.unwrap_or(0.0) as f32;
    (
        p.justification.map(align),
        ParaStyle {
            align: None,
            indent_first: value(p.first_line_indent),
            indent_left: value(p.start_indent),
            indent_right: value(p.end_indent),
            space_before: value(p.space_before),
            space_after: value(p.space_after),
            every_line: p.every_line_composer == Some(true),
            hyphenate: p.auto_hyphenate == Some(true),
        },
    )
}

/// What stops the text from coming in as editable text, if anything.
fn blocker(data: &LayerTextData) -> Option<&'static str> {
    if text_warp::read(data.warp.as_ref()).is_err() {
        return Some("of the way it is warped");
    }
    let boxed = data.shape_type == Some(TextShapeType::Box);
    if data.orientation == Some(Orientation::Vertical) && boxed {
        return Some("the text is vertical and in a box");
    }
    if data.transform.as_ref().is_none_or(|t| t.len() < 6) {
        return Some("the text has no position");
    }
    None
}

/// The style the whole text starts from.
fn lead(data: &LayerTextData, normal: Option<&str>) -> TextStyle {
    let base = data.style.clone().unwrap_or_default();
    if base.font.as_ref().is_some_and(seen) {
        return base;
    }
    let runs = || data.style_runs.iter().flatten().map(|r| &r.style);
    let named = runs().find(|s| s.font.as_ref().is_some_and(seen));
    match named {
        Some(style) if runs().all(|s| s.font.is_some()) => on_top(style, &base),
        // A run without a font has that of the normal style.
        _ => TextStyle {
            font: normal.map(super::text_out::font),
            ..base
        },
    }
}

fn build(data: &LayerTextData, texts: &Texts, normal: Option<&str>) -> TextSpec {
    let lead = lead(data, normal);
    let base_char = char_style(&lead);
    let mut spec = TextSpec {
        text: data.text.replace("\r\n", "\n").replace('\r', "\n"),
        family: base_char.family.clone().unwrap_or_default(),
        face: base_char.face.clone().unwrap_or_default(),
        size: base_char.size.unwrap_or(12.0),
        color: base_char.color.unwrap_or([0, 0, 0, 255]),
        bold: base_char.bold.unwrap_or(false),
        italic: base_char.italic.unwrap_or(false),
        tracking: base_char.tracking.unwrap_or(0.0),
        anti_alias: match data.anti_alias {
            Some(Smoothing::None) => AntiAlias::None,
            Some(Smoothing::Sharp) => AntiAlias::Sharp,
            Some(Smoothing::Crisp) => AntiAlias::Crisp,
            Some(Smoothing::Strong) => AntiAlias::Strong,
            _ => AntiAlias::Smooth,
        },
        ..TextSpec::default()
    };
    let auto = data.paragraph_style.as_ref().and_then(|p| p.auto_leading);
    if let Some(ratio) = auto.filter(|&r| r > 0.0) {
        spec.leading = ratio as f32;
    }
    if let (Some(false), Some(leading)) = (lead.auto_leading, lead.leading)
        && spec.size > 0.0
        && leading > 0.0
    {
        spec.leading = leading as f32 / spec.size;
    }
    let t = data.transform.as_deref().unwrap_or(&[]);
    spec.transform = [t[0], t[1], t[2], t[3], t[4], t[5]];
    spec.warp = text_warp::read(data.warp.as_ref()).unwrap_or_default();
    spec.vertical = data.orientation == Some(Orientation::Vertical);
    spec.sideways = spec.vertical && lead.baseline_direction == Some(2.0);
    runs(data, &lead, &mut spec, &base_char);
    paragraphs(data, &mut spec);
    if let Some(index) = data.index.filter(|i| *i >= 0.0) {
        texts.switches(index as usize, &mut spec);
        spec.on_path = texts.path(index as usize, spec.align);
    }
    if spec.on_path.is_none()
        && data.shape_type == Some(TextShapeType::Box)
        && let Some(b) = data.box_bounds.as_ref().filter(|b| b.len() >= 4)
    {
        spec.box_width = Some((b[2] - b[0]) as f32);
        // Our origin is a baseline below the top left corner of the box.
        let rise = f64::from(spec.size) * ASCENT;
        spec.box_span = Some([-rise as f32, (b[3] - b[1] - rise) as f32]);
        let [a, c, e, g, ..] = spec.transform;
        spec.transform[4] += a * b[0] + e * (b[1] + rise);
        spec.transform[5] += c * b[0] + g * (b[1] + rise);
    }
    spec
}

/// The text as a Photogon layer description, or `None` (with a note) when
/// the layer has to stay pixels. `settings` is the layer's own text block.
pub fn spec(
    data: &LayerTextData,
    settings: Option<&[u8]>,
    texts: &Texts,
    name: &str,
    warnings: &mut Warnings,
) -> Option<TextSpec> {
    if let Some(why) = blocker(data) {
        warnings.layer(&format!("Text is imported as pixels because {why}"), name);
        return None;
    }
    let spec = build(data, texts, settings.and_then(normal_font).as_deref());
    let missing = names::missing(&spec);
    let note = if missing.is_empty() {
        "Text was set up again by Photogon, so its line breaks and spacing can differ slightly from Photoshop's".into()
    } else {
        format!(
            "{} is not installed. The text keeps the look it has in the file until you change it; then another font takes its place",
            missing.join(", ")
        )
    };
    warnings.layer(&note, name);
    Some(spec)
}
