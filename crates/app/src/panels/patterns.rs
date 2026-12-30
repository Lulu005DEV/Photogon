//! The Patterns panel: the built-in and saved patterns, and a way to add
//! your own.

use egui::{Button, Image, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui, vec2};
use photogon_core::fill::{Builtin, Pattern};

use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::patterns::PatternChoice;

const CELL: f32 = 38.0;

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let mut entries: Vec<(PatternChoice, Pattern)> = Builtin::ALL
        .iter()
        .map(|&(b, _)| (PatternChoice::Builtin(b), b.pattern()))
        .collect();
    entries.extend(
        app.patterns
            .saved
            .iter()
            .map(|p| (PatternChoice::Saved(p.name.clone()), p.clone())),
    );
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        for (choice, tile) in &entries {
            let texture = app.patterns.picture(ui.ctx(), tile);
            let (rect, response) = ui.allocate_exact_size(vec2(CELL, CELL), Sense::click());
            Image::new((texture.id(), vec2(CELL - 4.0, CELL - 4.0))).paint_at(
                ui,
                Rect::from_min_size(rect.min + vec2(2.0, 2.0), vec2(CELL - 4.0, CELL - 4.0)),
            );
            if *choice == app.tools.options.pattern {
                let edge = Stroke::new(2.0, crate::theme::accent());
                ui.painter()
                    .rect_stroke(rect, 2.0, edge, StrokeKind::Inside);
            }
            let tip = format!("{} ({} × {})", tile.name, tile.w, tile.h);
            if response.on_hover_text(tip).clicked() {
                picked = Some(choice.clone());
            }
        }
    });
    if let Some(choice) = picked {
        app.tools.options.pattern = choice;
    }
    keeping(app, ui);
}

fn keeping(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        let label = ui.label("Pattern name");
        ui.add(
            TextEdit::singleline(&mut app.patterns.name)
                .desired_width(100.0)
                .hint_text("Name"),
        )
        .labelled_by(label.id);
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Add to library")
            .on_hover_text("Adds the selection, or the whole picture, as a pattern")
            .clicked()
        {
            app.run(&ctx, Command::AddPattern);
        }
        if ui.button("Draw a new tile").clicked() {
            app.run(&ctx, Command::NewPatternTile);
        }
        let chosen = match &app.tools.options.pattern {
            PatternChoice::Saved(name) => Some(name.clone()),
            PatternChoice::Builtin(_) => None,
        };
        if ui
            .add_enabled(chosen.is_some(), Button::new("Delete pattern"))
            .clicked()
            && let Some(name) = chosen
        {
            app.patterns.remove(&name);
            app.tools.options.pattern = PatternChoice::default();
            app.status = format!("Pattern {name} deleted.");
        }
    });
    ui.weak("Tiles are saved on disk and usable in every document.");
}
