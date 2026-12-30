//! Editable text in a saved PSD: the text, its styles, paragraphs and box.
//!
//! Text on a path is saved as pixels: Photoshop keeps the path in a block for
//! the whole file that nobody has described, and a wrong one could stop the
//! file from opening.

use ag_psd::psd::{
    AntiAlias as Smoothing, Color, Font, Justification, LayerTextData, Orientation, ParagraphStyle,
    ParagraphStyleRun, Rgb, TextShapeType, TextStyle, TextStyleRun,
};

use super::{Warnings, text_warp};
use crate::doc::{
    AntiAlias, AutoKern, Caps, CharStyle, Layer, ParaStyle, Script, TextAlign, TextSpec,
};
use crate::text::names;

pub(super) fn font(name: &str) -> Font {
    Font {
        name: name.to_owned(),
        script: Some(0.0),
        font_type: Some(0.0),
        synthetic: Some(0.0),
    }
}

fn colour([r, g, b, _]: [u8; 4]) -> Color {
    Color::Rgb(Rgb {
        r: f64::from(r),
        g: f64::from(g),
        b: f64::from(b),
    })
}

fn justification(a: TextAlign) -> Justification {
    match a {
        TextAlign::Left => Justification::Left,
        TextAlign::Center => Justification::Center,
        TextAlign::Right => Justification::Right,
        TextAlign::JustifyLeft => Justification::JustifyLeft,
        TextAlign::JustifyCenter => Justification::JustifyCenter,
        TextAlign::JustifyRight => Justification::JustifyRight,
        TextAlign::JustifyAll => Justification::JustifyAll,
    }
}

/// The settings every run starts from, with the font looked up by name.
fn base_style(spec: &TextSpec, name: &str, warnings: &mut Warnings) -> TextStyle {
    let found = names::face(&spec.family, &spec.face, spec.bold, spec.italic);
    if found.is_none() {
        let note = "The font is not installed here, so Photoshop may substitute another";
        warnings.layer(note, name);
    }
    let ps = found.as_ref().map_or_else(
        || spec.family.replace(' ', ""),
        |f| f.face.postscript.clone(),
    );
    TextStyle {
        font: Some(font(&ps)),
        font_size: Some(f64::from(spec.size)),
        faux_bold: Some(found.as_ref().is_some_and(|f| f.faux_bold)),
        faux_italic: Some(found.as_ref().is_some_and(|f| f.faux_italic)),
        auto_leading: Some(true),
        auto_kerning: Some(true),
        leading: Some(f64::from(spec.size * spec.leading)),
        tracking: Some(f64::from(spec.tracking)),
        fill_color: Some(colour(spec.color)),
        baseline_direction: spec
            .vertical
            .then_some(if spec.sideways { 2.0 } else { 1.0 }),
        ..TextStyle::default()
    }
}

/// Only what `c` changes, for a run on top of the base style.
fn run_style(spec: &TextSpec, c: &CharStyle, name: &str, warnings: &mut Warnings) -> TextStyle {
    let mut s = TextStyle::default();
    if c.family.is_some() || c.face.is_some() || c.bold.is_some() || c.italic.is_some() {
        let family = c.family.clone().unwrap_or_else(|| spec.family.clone());
        let own = if c.family.is_some() { "" } else { &spec.face };
        let style = c.face.as_deref().unwrap_or(own);
        let bold = c.bold.unwrap_or(spec.bold);
        let italic = c.italic.unwrap_or(spec.italic);
        let face = names::face(&family, style, bold, italic);
        if face.is_none() {
            warnings.layer("A font used in the text is not installed here", name);
        }
        let ps = face
            .as_ref()
            .map_or_else(|| family.replace(' ', ""), |f| f.face.postscript.clone());
        s.font = Some(font(&ps));
        s.faux_bold = Some(face.as_ref().is_some_and(|f| f.faux_bold));
        s.faux_italic = Some(face.as_ref().is_some_and(|f| f.faux_italic));
    }
    s.font_size = c.size.map(f64::from);
    s.fill_color = c.color.map(colour);
    s.tracking = c.tracking.map(f64::from);
    s.kerning = c.kerning.map(f64::from);
    match c.auto_kern {
        Some(AutoKern::Off) => s.auto_kerning = Some(false),
        Some(AutoKern::Optical) => warnings.layer("Optical kerning is saved as Metrics", name),
        _ => {}
    }
    if let Some(l) = c.leading.filter(|&l| l > 0.0) {
        s.auto_leading = Some(false);
        s.leading = Some(f64::from(l));
    }
    s.baseline_shift = c.baseline.map(f64::from);
    s.horizontal_scale = c.h_scale.map(f64::from);
    s.vertical_scale = c.v_scale.map(f64::from);
    s.font_caps = c.caps.map(|k| match k {
        Caps::Normal => 0.0,
        Caps::Small => 1.0,
        Caps::All => 2.0,
    });
    s.font_baseline = c.script.map(|k| match k {
        Script::Normal => 0.0,
        Script::Super => 1.0,
        Script::Sub => 2.0,
    });
    s.underline = c.underline;
    s.strikethrough = c.strike;
    for tag in c.features.iter().flatten() {
        match tag.as_str() {
            "-liga" => s.ligatures = Some(false),
            "liga" => s.ligatures = Some(true),
            "dlig" => s.d_ligatures = Some(true),
            other => warnings.layer(
                &format!("The OpenType feature \u{201c}{other}\u{201d} is not saved"),
                name,
            ),
        }
    }
    s
}

fn paragraph(spec: &TextSpec, p: &ParaStyle) -> ParagraphStyle {
    ParagraphStyle {
        justification: Some(justification(p.align.unwrap_or(spec.align))),
        first_line_indent: Some(f64::from(p.indent_first)),
        start_indent: Some(f64::from(p.indent_left)),
        end_indent: Some(f64::from(p.indent_right)),
        space_before: Some(f64::from(p.space_before)),
        space_after: Some(f64::from(p.space_after)),
        auto_leading: Some(f64::from(spec.leading)),
        every_line_composer: Some(p.every_line),
        auto_hyphenate: Some(p.hyphenate),
        ..ParagraphStyle::default()
    }
}

/// Lengths in UTF-16 units, which is what a PSD counts in.
fn units(chars: &[char]) -> f64 {
    chars.iter().map(|c| c.len_utf16()).sum::<usize>() as f64
}

/// The PSD description of a text layer, or `None` when the layer is better
/// saved as pixels only.
pub fn data(layer: &Layer, spec: &TextSpec, warnings: &mut Warnings) -> Option<LayerTextData> {
    let name = &layer.props.name;
    if spec.on_path.is_some() {
        let note = "Text on a path is saved as pixels, not as editable text";
        warnings.layer(note, name);
        return None;
    }
    let chars: Vec<char> = spec.text.chars().collect();
    let style = base_style(spec, name, warnings);
    let mut style_runs = Vec::new();
    let mut at = 0;
    for run in &spec.runs {
        let end = (at + run.len).min(chars.len());
        style_runs.push(TextStyleRun {
            length: units(&chars[at..end]),
            style: run_style(spec, &run.style, name, warnings),
        });
        at = end;
    }
    let mut paragraph_runs = Vec::new();
    for n in 0..spec.paragraph_count() {
        let range = spec.paragraph_range(n);
        // Each paragraph counts its line break too.
        let length = units(&chars[range.start.min(chars.len())..range.end.min(chars.len())]) + 1.0;
        paragraph_runs.push(ParagraphStyleRun {
            length,
            style: paragraph(spec, &spec.para_style(n)),
        });
    }
    let (ox, oy) = layer.props.offset;
    let mut t = spec.transform.to_vec();
    t[4] += f64::from(ox);
    t[5] += f64::from(oy);
    let ink = layer.pixel_bounds();
    let (left, top) = (
        f64::from(ink.x - ox) - spec.transform[4],
        f64::from(ink.y - oy) - spec.transform[5],
    );
    let mut out = LayerTextData {
        text: spec.text.clone(),
        transform: Some(t),
        left: Some(left),
        top: Some(top),
        right: Some(left + f64::from(ink.w)),
        bottom: Some(top + f64::from(ink.h)),
        style: Some(style),
        style_runs: (!style_runs.is_empty()).then_some(style_runs),
        paragraph_style: Some(paragraph(spec, &ParaStyle::default())),
        paragraph_style_runs: Some(paragraph_runs),
        shape_type: Some(TextShapeType::Point),
        orientation: Some(if spec.vertical {
            Orientation::Vertical
        } else {
            Orientation::Horizontal
        }),
        warp: spec.warp.as_ref().and_then(text_warp::write),
        anti_alias: Some(match spec.anti_alias {
            AntiAlias::None => Smoothing::None,
            AntiAlias::Sharp => Smoothing::Sharp,
            AntiAlias::Crisp => Smoothing::Crisp,
            AntiAlias::Strong => Smoothing::Strong,
            AntiAlias::Smooth => Smoothing::Smooth,
        }),
        ..LayerTextData::default()
    };
    if let Some(width) = spec.box_width.filter(|_| !spec.vertical) {
        // A box's origin is its top left corner; ours is the first baseline.
        let top = spec
            .text_box()
            .map_or(-f64::from(spec.size) * ASCENT, |[top, _]| f64::from(top));
        if let Some(t) = out.transform.as_mut() {
            (t[4], t[5]) = (t[4] + t[2] * top, t[5] + t[3] * top);
        }
        let height = spec
            .text_box()
            .map_or(f64::from(ink.h.max(spec.size as i32)), |[a, b]| {
                f64::from(b - a)
            });
        out.shape_type = Some(TextShapeType::Box);
        out.box_bounds = Some(vec![0.0, 0.0, f64::from(width), height]);
    }
    Some(out)
}

/// Where the top of a line is above its baseline, as a fraction of the size
/// (the same constant the Type tool uses to place a box).
pub const ASCENT: f64 = 0.85;
