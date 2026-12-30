//! Style runs and paragraph settings of an opened PSD's text.

use ag_psd::psd::{LayerTextData, ParagraphStyle, TextStyle, TextStyleRun};

use super::text_in::{align, char_style, para};
use crate::doc::{CharStyle, ParaStyle, StyleRun, TextSpec};

/// `run` with what only the whole text's own style says.
pub(super) fn on_top(run: &TextStyle, whole: &TextStyle) -> TextStyle {
    let mut out = run.clone();
    macro_rules! take {
        ($($f:ident),+) => { $(if out.$f.is_none() { out.$f = whole.$f.clone(); })+ };
    }
    take!(
        font,
        font_size,
        faux_bold,
        faux_italic,
        fill_color,
        tracking
    );
    take!(auto_kerning, kerning, auto_leading, leading, baseline_shift);
    take!(horizontal_scale, vertical_scale, font_caps, font_baseline);
    take!(
        underline,
        strikethrough,
        ligatures,
        d_ligatures,
        baseline_direction
    );
    out
}

/// Style runs, counted in UTF-16 units in the file and in characters here.
pub(super) fn runs(data: &LayerTextData, whole: &TextStyle, spec: &mut TextSpec, base: &CharStyle) {
    // Text all in one style has no runs in the file.
    let one = [TextStyleRun {
        length: spec.text.encode_utf16().count() as _,
        style: TextStyle::default(),
    }];
    let list = data.style_runs.as_deref().filter(|r| !r.is_empty());
    let chars: Vec<char> = spec.text.chars().collect();
    let mut at = 0;
    let mut units = 0usize;
    for run in list.unwrap_or(&one) {
        let mut take = 0;
        let want = run.length as usize;
        while at + take < chars.len() && units < want {
            units += chars[at + take].len_utf16();
            take += 1;
        }
        units = 0;
        let mut style = char_style(&on_top(&run.style, whole));
        // Only what differs from the layer's own settings is a run.
        macro_rules! same {
            ($($f:ident),+) => { $(if style.$f == base.$f { style.$f = None; })+ };
        }
        same!(family, face, size, color, bold, italic, tracking);
        let size = style.size.unwrap_or(spec.size);
        let usual = size * spec.leading;
        style.leading = style.leading.filter(|l| (l - usual).abs() > 0.01);
        if !style.is_empty() && take > 0 {
            spec.runs.push(StyleRun { len: take, style });
        } else if take > 0 {
            spec.runs.push(StyleRun {
                len: take,
                style: CharStyle::default(),
            });
        }
        at += take;
    }
    if spec.runs.iter().all(|r| r.style.is_empty()) {
        spec.runs.clear();
    } else if at < chars.len() {
        spec.runs.push(StyleRun {
            len: chars.len() - at,
            style: CharStyle::default(),
        });
    }
}

/// `run` with what only the style of all paragraphs says.
fn para_on_top(run: &ParagraphStyle, whole: &ParagraphStyle) -> ParagraphStyle {
    let mut out = run.clone();
    macro_rules! take {
        ($($f:ident),+) => { $(if out.$f.is_none() { out.$f = whole.$f; })+ };
    }
    take!(justification, first_line_indent, start_indent, end_indent);
    take!(
        space_before,
        space_after,
        auto_hyphenate,
        every_line_composer
    );
    out
}

/// Paragraph settings; a paragraph run's length includes its line break.
pub(super) fn paragraphs(data: &LayerTextData, spec: &mut TextSpec) {
    let whole = data.paragraph_style.clone().unwrap_or_default();
    spec.align = whole.justification.map_or(spec.align, align);
    let chars: Vec<char> = spec.text.chars().collect();
    // Paragraphs that are all alike have no runs in the file.
    let runs = data.paragraph_style_runs.as_deref().unwrap_or_default();
    let (mut at, mut run, mut left) = (0, 0, runs.first().map_or(0, |r| r.length as usize));
    for n in 0..spec.paragraph_count() {
        while left == 0 && run + 1 < runs.len() {
            run += 1;
            left = runs[run].length as usize;
        }
        let own = runs.get(run).map(|r| para_on_top(&r.style, &whole));
        let (a, p) = para(own.as_ref().unwrap_or(&whole));
        let a = a.filter(|&a| a != spec.align);
        spec.set_para(n, |q| {
            *q = ParaStyle { align: a, ..p };
        });
        let end = spec.paragraph_range(n).end + 1;
        for c in chars.get(at..end.min(chars.len())).unwrap_or_default() {
            left = left.saturating_sub(c.len_utf16());
        }
        at = end;
    }
}
