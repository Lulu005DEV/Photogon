//! Settings of whole paragraphs: alignment and the Paragraph panel.

use photogon_core::LayerId;
use photogon_core::doc::{ParaStyle, TextAlign, TextSpec};

use super::{spec_of, update_text};
use crate::app::PhotogonApp;

/// Paragraphs the formatting applies to, or `None` for every paragraph.
fn paragraphs(app: &PhotogonApp, id: LayerId, spec: &TextSpec) -> Option<(usize, usize)> {
    let sel = app
        .tools
        .text
        .as_ref()
        .filter(|s| s.layer == id)?
        .selection();
    let end = if sel.is_empty() {
        sel.start
    } else {
        sel.end - 1
    };
    let (first, last) = (spec.paragraph_at(sel.start), spec.paragraph_at(end));
    let all = first == 0 && last + 1 >= spec.paragraph_count();
    (!all).then_some((first, last))
}

pub fn align(app: &mut PhotogonApp, id: Option<LayerId>, a: TextAlign) {
    let Some(id) = id else {
        app.tools.options.text.align = a;
        app.tools.options.text_para.align = None;
        return;
    };
    let Some(spec) = spec_of(app, id) else {
        return;
    };
    match paragraphs(app, id, &spec) {
        Some((first, last)) => update_text(app, id, |s| {
            for n in first..=last {
                s.set_para(n, |p| p.align = Some(a));
            }
        }),
        None => update_text(app, id, |s| {
            s.align = a;
            for p in &mut s.paras {
                p.align = None;
            }
        }),
    }
}

/// Changes the paragraph settings of the selected paragraphs (or all).
pub fn paragraph(app: &mut PhotogonApp, id: Option<LayerId>, change: impl Fn(&mut ParaStyle)) {
    let Some(id) = id else {
        return change(&mut app.tools.options.text_para);
    };
    let Some(spec) = spec_of(app, id) else {
        return;
    };
    let (first, last) =
        paragraphs(app, id, &spec).unwrap_or((0, spec.paragraph_count().saturating_sub(1)));
    update_text(app, id, |s| {
        for n in first..=last {
            s.set_para(n, &change);
        }
    });
}
