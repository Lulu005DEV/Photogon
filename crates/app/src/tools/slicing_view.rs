//! How slices look on the canvas, and the options bars of the slice tools.

use egui::{Button, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, TextEdit, Ui};
use photogon_core::IRect;
use photogon_core::doc::SliceFormat;

use super::overlay::handle;
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::commands::Command;

fn screen(view: View, r: IRect) -> Rect {
    Rect::from_min_max(
        view.to_screen(Pos2::new(r.x as f32, r.y as f32)),
        view.to_screen(Pos2::new(r.right() as f32, r.bottom() as f32)),
    )
}

/// Outlines and names of every slice; the selected one has handles.
pub fn draw(app: &PhotogonApp, painter: &Painter, view: View) {
    let Some(tab) = app.tab() else {
        return;
    };
    let [r, g, b] = app.settings.view.slice_color;
    let edge = Color32::from_rgb(r, g, b);
    let selected = app.tools.slicing.selected;
    for slice in &tab.doc.extras.marks.slices {
        let area = screen(view, slice.rect);
        let on = selected == Some(slice.id);
        let width = if on { 2.0 } else { 1.0 };
        painter.rect_stroke(area, 0.0, Stroke::new(width, edge), StrokeKind::Inside);
        let name = painter.layout_no_wrap(
            slice.name.clone(),
            FontId::proportional(11.0),
            Color32::WHITE,
        );
        let at = area.left_top() + egui::vec2(3.0, 2.0);
        painter.rect_filled(
            Rect::from_min_size(at, name.size()).expand(1.0),
            1.0,
            Color32::from_black_alpha(130),
        );
        painter.galley(at, name, Color32::WHITE);
        if on {
            let (c, w, h) = (area.center(), area.width(), area.height());
            for dx in [-0.5, 0.0, 0.5] {
                for dy in [-0.5, 0.0, 0.5] {
                    if dx != 0.0 || dy != 0.0 {
                        handle(painter, c + egui::vec2(dx * w, dy * h));
                    }
                }
            }
        }
    }
    if let Some(r) = app.tools.slicing.rubber {
        painter.rect_stroke(
            screen(view, r),
            0.0,
            Stroke::new(1.0, Color32::WHITE),
            StrokeKind::Outside,
        );
    }
}

fn format_choice(ui: &mut Ui, format: &mut SliceFormat) -> bool {
    let before = *format;
    ui.selectable_value(format, SliceFormat::Png, "PNG");
    ui.selectable_value(format, SliceFormat::Jpeg, "JPEG");
    *format != before
}

/// The bar of the Slice tool.
pub fn bar_slice(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.label("New slices are saved as");
    format_choice(ui, &mut app.tools.options.slices.format);
    crate::widgets::hint(
        ui,
        "Drag a rectangle to cut a slice. Slice Select moves, resizes and renames them.",
    );
}

/// The bar of the Slice Select tool.
pub fn bar_select(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let selected = app.tools.slicing.selected;
    let current = app.tab().and_then(|t| {
        let slice = t
            .doc
            .extras
            .marks
            .slices
            .iter()
            .find(|s| Some(s.id) == selected)?;
        Some(slice.clone())
    });
    match current {
        Some(slice) => {
            rename(app, ui, slice.id, &slice.name);
            ui.label(format!(
                "{} \u{d7} {} px at {}, {}",
                slice.rect.w, slice.rect.h, slice.rect.x, slice.rect.y
            ));
            let mut format = slice.format;
            if format_choice(ui, &mut format)
                && let Some(tab) = app.tab_mut()
            {
                tab.edit("Slice Format", |doc| {
                    if let Some(s) = doc.extras.marks.slice_mut(slice.id) {
                        s.format = format;
                    }
                });
            }
            if ui.button("Delete slice").clicked() {
                super::slicing::delete(app);
            }
        }
        None => {
            crate::widgets::hint(
                ui,
                "Click a slice to select it. Drag it to move it, or an edge to resize it.",
            );
        }
    }
    let any = app
        .tab()
        .is_some_and(|t| !t.doc.extras.marks.slices.is_empty());
    if ui
        .add_enabled(any, Button::new("Export Slices\u{2026}"))
        .clicked()
    {
        app.run(&ctx, Command::ExportSlices);
    }
}

/// A box for the name; it is applied when the box loses focus.
fn rename(app: &mut PhotogonApp, ui: &mut Ui, id: u32, name: &str) {
    let mut text = match &app.tools.slicing.draft {
        Some((d, t)) if *d == id => t.clone(),
        _ => name.to_owned(),
    };
    let label = ui.label("Slice name");
    let edit = ui.add(TextEdit::singleline(&mut text).desired_width(120.0));
    let edit = edit.labelled_by(label.id);
    app.tools.slicing.draft = (edit.has_focus() || edit.changed()).then(|| (id, text.clone()));
    let text = text.trim().to_owned();
    if edit.lost_focus() && !text.is_empty() && text != name {
        if let Some(tab) = app.tab_mut() {
            tab.edit("Rename Slice", |doc| {
                if let Some(s) = doc.extras.marks.slice_mut(id) {
                    s.name = text;
                }
            });
        }
        app.tools.slicing.draft = None;
    }
}
