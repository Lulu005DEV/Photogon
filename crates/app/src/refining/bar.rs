//! The tools, their options, the status line and the keys of Select and
//! Mask.

use crate::widgets::Slider;
use egui::{Context, Event, Key, ScrollArea, Ui};
use photogon_ai::Model;

use super::{Brushing, strokes};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::icons::{self, Icon};
use crate::theme;

pub(super) fn tools(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(s) = &mut app.refining else {
        return;
    };
    ui.add_space(4.0);
    ui.vertical_centered(|ui| {
        for (tool, icon, name, _) in Brushing::ALL {
            if icons::button(ui, icon, name, s.tool == tool, 34.0).clicked() {
                s.tool = tool;
                s.stroke = None;
            }
        }
    });
}

pub(super) fn options(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let (mut subject, mut hair) = (false, false);
    let by_model = app.model(Model::Subject).is_some();
    ScrollArea::horizontal()
        .id_salt("refine-bar")
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let Some(s) = &mut app.refining else {
                    return;
                };
                ui.colored_label(theme::accent(), "Select and Mask (basic)");
                ui.separator();
                let (more, less) = match s.tool {
                    Brushing::Edge => ("Expand Detection Area", "Restore Original Edge (Alt)"),
                    Brushing::Hand | Brushing::Zoom => {
                        crate::widgets::hint(
                            ui,
                            "Space moves the picture with any tool, Ctrl+Space zooms.",
                        );
                        return;
                    }
                    _ => ("Add to Selection", "Subtract from Selection (Alt)"),
                };
                if icons::button(ui, Icon::SelAdd, more, !s.taking, 24.0).clicked() {
                    s.taking = false;
                }
                if icons::button(ui, Icon::SelSub, less, s.taking, 24.0).clicked() {
                    s.taking = true;
                }
                if s.tool.is_brush() {
                    let label = ui.label("Size");
                    let size = Slider::new(&mut s.size, 1.0..=1000.0)
                        .logarithmic(true)
                        .suffix(" px");
                    ui.add(size.max_decimals(0)).labelled_by(label.id);
                }
                if s.tool == Brushing::Brush {
                    let label = ui.label("Hardness");
                    let mut percent = s.hardness * 100.0;
                    let slider = Slider::new(&mut percent, 0.0..=100.0).suffix("%");
                    if ui
                        .add(slider.max_decimals(0))
                        .labelled_by(label.id)
                        .changed()
                    {
                        s.hardness = percent / 100.0;
                    }
                }
                if matches!(s.tool, Brushing::Quick | Brushing::Object) {
                    ui.checkbox(&mut s.all_layers, "Sample All Layers");
                }
                ui.separator();
                let tip = if by_model {
                    "Selects the main subject, found by the model BiRefNet lite."
                } else {
                    "Selects what stands out most. Basic: no trained model."
                };
                subject = ui.button("Select Subject").on_hover_text(tip).clicked();
                hair = ui
                    .button("Refine Hair")
                    .on_hover_text("Finds hair and fur at the edge with the model BiRefNet lite.")
                    .clicked();
                if s.tool == Brushing::Edge {
                    crate::widgets::hint(
                        ui,
                        "Paint over hair, fur and other soft edges. Color matting, no trained model.",
                    );
                }
            });
        });
    if subject {
        strokes::subject(app, &ctx);
    } else if hair {
        strokes::hair(app, &ctx);
    }
}

pub(super) fn status(app: &PhotogonApp, ui: &mut Ui) {
    ui.horizontal_centered(|ui| {
        if let Some(tab) = app.tab() {
            ui.label(format!("{:.0}%", tab.view.zoom * 100.0));
            ui.separator();
        }
        if app.jobs.is_busy() {
            crate::widgets::busy(ui);
            ui.weak("Working…");
        } else if app.status.is_empty() {
            ui.weak(crate::settings::keys(
                "Alt takes away. F next view, J edge, P original, [ and ] size, Ctrl+Z undo, \
                 Enter OK, Esc Cancel.",
            ));
        } else {
            ui.label(&app.status);
        }
    });
}

/// The view commands that keep their shortcuts in here.
const VIEWS: [Command; 4] = [
    Command::ZoomIn,
    Command::ZoomOut,
    Command::ZoomFit,
    Command::ZoomActual,
];

pub(super) fn keys(app: &mut PhotogonApp, ctx: &Context) {
    if ctx.egui_wants_keyboard_input() || app.dialog.is_some() {
        return;
    }
    for command in VIEWS {
        let shortcuts = app.keymap.table();
        let mine = shortcuts.iter().filter(|(_, c)| *c == command);
        let hit = mine
            .map(|(s, _)| *s)
            .any(|s| ctx.input_mut(|i| crate::commands::exact::consume(i, &s)));
        if hit {
            app.run(ctx, command);
        }
    }
    let pressed: Vec<(Key, egui::Modifiers)> = ctx.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => Some((*key, *modifiers)),
                _ => None,
            })
            .collect()
    });
    // An open list has Escape and Enter for itself.
    let listing = egui::Popup::is_any_open(ctx);
    for (key, held) in pressed {
        if listing && matches!(key, Key::Escape | Key::Enter) {
            continue;
        }
        if key == Key::Escape {
            return super::cancel(app);
        }
        if key == Key::Enter {
            return super::accept(app, ctx);
        }
        let Some(s) = &mut app.refining else {
            return;
        };
        match (key, held.command, held.shift) {
            (Key::Z, true, false) => s.undo(),
            (Key::Z, true, true) | (Key::Y, true, _) => s.redo(),
            (_, true, _) => {}
            (Key::OpenBracket, ..) => s.size = (s.size / 1.15).floor().max(1.0),
            (Key::CloseBracket, ..) => s.size = (s.size * 1.15).ceil().min(1000.0),
            (Key::F, ..) => {
                s.prefs.look = s.prefs.look.next();
                s.redraw = true;
            }
            (Key::J, ..) => {
                s.show_edge = !s.show_edge;
                s.redraw = true;
            }
            (Key::P, ..) => {
                s.show_original = !s.show_original;
                s.redraw = true;
            }
            _ => {
                if let Some(t) = Brushing::ALL.iter().find(|t| t.3 == key) {
                    s.tool = t.0;
                    s.stroke = None;
                }
            }
        }
    }
}
