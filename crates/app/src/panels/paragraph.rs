//! The Paragraph panel: alignment, indents, spacing and the paragraph box.

use egui::{DragValue, Ui};
use photogon_core::doc::{ParaStyle, TextAlign, TextSpec};

use crate::app::PhotogonApp;
use crate::icons::{Prim, prim_button, typing};
use crate::tools::text_format::{self, Change};
use crate::tools::update_text;

type Row = (TextAlign, &'static [Prim], &'static str);

const ALIGNS: [Row; 7] = [
    (TextAlign::Left, typing::LEFT, "Align left"),
    (TextAlign::Center, typing::CENTER, "Align center"),
    (TextAlign::Right, typing::RIGHT, "Align right"),
    (TextAlign::JustifyLeft, typing::JUSTIFY_LEFT, "Justify left"),
    (
        TextAlign::JustifyCenter,
        typing::JUSTIFY_CENTER,
        "Justify center",
    ),
    (
        TextAlign::JustifyRight,
        typing::JUSTIFY_RIGHT,
        "Justify right",
    ),
    (TextAlign::JustifyAll, typing::JUSTIFY_ALL, "Justify all"),
];

/// Automatic line spacing: what (Auto) leading in the Character panel means.
fn auto_leading(app: &mut PhotogonApp, ui: &mut Ui, shown: &text_format::Shown) {
    let mut percent = shown.spec.leading * 100.0;
    ui.horizontal(|ui| {
        let name = ui.label("Auto leading");
        let drag = DragValue::new(&mut percent)
            .range(50.0..=500.0)
            .max_decimals(1)
            .suffix(" %");
        let tip = "Line spacing where the Character panel says (Auto), as a share of the size";
        let r = ui.add(drag).labelled_by(name.id).on_hover_text(tip);
        if r.changed() {
            let change = Change {
                leading: Some(percent / 100.0),
                ..Change::default()
            };
            text_format::apply(app, shown.id, &change);
        }
    });
}

fn spacing(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
) -> bool {
    let name = ui.label(label);
    ui.add(DragValue::new(value).range(range).speed(0.5).suffix(" px"))
        .labelled_by(name.id)
        .changed()
}

fn indents(ui: &mut Ui, p: &mut ParaStyle) -> bool {
    let before = *p;
    ui.horizontal(|ui| {
        spacing(ui, "Left indent", &mut p.indent_left, 0.0..=5000.0);
        spacing(ui, "Right indent", &mut p.indent_right, 0.0..=5000.0);
    });
    ui.horizontal(|ui| {
        spacing(ui, "First line", &mut p.indent_first, -5000.0..=5000.0);
    });
    ui.horizontal(|ui| {
        spacing(ui, "Space before", &mut p.space_before, 0.0..=5000.0);
        spacing(ui, "after", &mut p.space_after, 0.0..=5000.0);
    });
    *p != before
}

/// How the lines of a paragraph are broken.
fn breaking(ui: &mut Ui, p: &mut ParaStyle) -> bool {
    let before = *p;
    ui.checkbox(&mut p.hyphenate, "Hyphenate").on_hover_text(
        "Split long words at the end of a line, in a paragraph box. Knows English words",
    );
    ui.checkbox(&mut p.every_line, "Every-line Composer")
        .on_hover_text(
            "Break all lines of the paragraph together, so that they come out evenly, \
             instead of filling one after the other",
        );
    *p != before
}

fn boxed(app: &mut PhotogonApp, ui: &mut Ui, id: photogon_core::LayerId, spec: &TextSpec) {
    match spec.box_width {
        None => {
            if ui
                .button("Convert to paragraph text")
                .on_hover_text("Wrap the text inside a box, so it can be justified")
                .clicked()
            {
                update_text(app, id, TextSpec::make_box);
            }
        }
        Some(mut width) => {
            ui.horizontal(|ui| {
                let name = ui.label("Box width");
                let r = ui
                    .add(
                        DragValue::new(&mut width)
                            .range(10.0..=20000.0)
                            .suffix(" px"),
                    )
                    .labelled_by(name.id);
                if r.changed() {
                    update_text(app, id, |s| s.box_width = Some(width));
                }
            });
            height(app, ui, id, spec);
            if ui.button("Convert to point text").clicked() {
                update_text(app, id, TextSpec::drop_box);
            }
        }
    }
}

/// The height of the paragraph box, for text whose box has one.
fn height(app: &mut PhotogonApp, ui: &mut Ui, id: photogon_core::LayerId, spec: &TextSpec) {
    let Some([top, bottom]) = spec.text_box() else {
        return;
    };
    let mut tall = bottom - top;
    ui.horizontal(|ui| {
        let name = ui.label("Box height");
        let field = DragValue::new(&mut tall).range(8.0..=20000.0).suffix(" px");
        if ui.add(field).labelled_by(name.id).changed() {
            update_text(app, id, |s| s.box_span = Some([top, top + tall]));
        }
    });
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let shown = text_format::shown_or_next(app);
    let id = shown.id;
    let mut p = shown.spec.para_style(shown.paragraph);
    let current = p.align.unwrap_or(shown.spec.align);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (align, picture, name) in ALIGNS {
            let on = current == align;
            if prim_button(ui, picture, name, on, 26.0).clicked() && !on {
                text_format::align(app, id, align);
            }
        }
    });
    let before = p;
    let moved = indents(ui, &mut p);
    if breaking(ui, &mut p) || moved {
        let (a, b) = (before, p);
        text_format::paragraph(app, id, move |q| {
            if a.indent_left != b.indent_left {
                q.indent_left = b.indent_left;
            }
            if a.indent_right != b.indent_right {
                q.indent_right = b.indent_right;
            }
            if a.indent_first != b.indent_first {
                q.indent_first = b.indent_first;
            }
            if a.space_before != b.space_before {
                q.space_before = b.space_before;
            }
            if a.space_after != b.space_after {
                q.space_after = b.space_after;
            }
            if a.hyphenate != b.hyphenate {
                q.hyphenate = b.hyphenate;
            }
            if a.every_line != b.every_line {
                q.every_line = b.every_line;
            }
        });
    }
    auto_leading(app, ui, &shown);
    if let Some(id) = id {
        ui.separator();
        boxed(app, ui, id, &shown.spec);
    }
}
