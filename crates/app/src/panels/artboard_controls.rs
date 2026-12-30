//! The size, position and background of an artboard.

use egui::{ComboBox, DragValue, Ui};
use photogon_core::color::{BLACK, Rgba8, WHITE};
use photogon_core::doc::Artboard;
use photogon_core::{IRect, LayerId};

use crate::app::PhotogonApp;
use crate::dialogs::style_widgets as widgets;
use crate::tools::board_parts::SIZES;

/// The background in words, and the colour that stands for it.
fn grounds(now: Option<Rgba8>) -> [(&'static str, Option<Rgba8>); 4] {
    let own = now
        .filter(|c| ![WHITE, BLACK].contains(c))
        .unwrap_or([200, 200, 200, 255]);
    [
        ("White", Some(WHITE)),
        ("Black", Some(BLACK)),
        ("Transparent", None),
        ("Custom", Some(own)),
    ]
}

fn number(ui: &mut Ui, label: &str, value: &mut i32) -> bool {
    let name = ui.label(label);
    let drag = DragValue::new(value)
        .speed(1.0)
        .suffix(" px")
        .update_while_editing(false);
    let r = ui.add_sized([80.0, 20.0], drag).labelled_by(name.id);
    r.drag_stopped() || r.lost_focus()
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let found = app.tab().and_then(|t| {
        let id = t.doc.active?;
        Some((id, t.doc.artboard(id)?))
    });
    let Some((id, board)) = found else {
        return;
    };
    ui.separator();
    ui.weak("Artboard");
    place(app, ui, id, board);
    background(app, ui, id, board);
    ui.weak("What lies outside the artboard is hidden. The canvas follows it.");
}

fn place(app: &mut PhotogonApp, ui: &mut Ui, id: LayerId, board: Artboard) {
    let real = board.rect();
    let key = ui.scope_id().with("artboard-numbers");
    // What is typed so far, until it is done.
    let mut r = ui
        .data(|d| d.get_temp::<(IRect, IRect)>(key))
        .filter(|t| t.0 == real)
        .map_or(real, |t| t.1);
    let mut done = false;
    egui::Grid::new("artboard-numbers")
        .num_columns(4)
        .show(ui, |ui| {
            done |= number(ui, "W", &mut r.w);
            done |= number(ui, "X", &mut r.x);
            ui.end_row();
            done |= number(ui, "H", &mut r.h);
            done |= number(ui, "Y", &mut r.y);
            ui.end_row();
        });
    let known = SIZES
        .iter()
        .find(|s| (s.1 as i32, s.2 as i32) == (real.w, real.h));
    ComboBox::from_id_salt("artboard-preset")
        .selected_text(known.map_or("Custom size", |s| s.0))
        .height(420.0)
        .show_ui(ui, |ui| {
            for &(name, w, h) in SIZES {
                let on = known.is_some_and(|k| k.0 == name);
                if ui
                    .selectable_label(on, format!("{name}  {w} × {h}"))
                    .clicked()
                {
                    (r.w, r.h) = (w as i32, h as i32);
                    done = true;
                }
            }
        });
    (r.w, r.h) = (r.w.clamp(1, 30_000), r.h.clamp(1, 30_000));
    if !done || r == real {
        ui.data_mut(|d| d.insert_temp(key, (real, r)));
        return;
    }
    ui.data_mut(|d| d.remove::<(IRect, IRect)>(key));
    if let Some(tab) = app.tab_mut() {
        tab.set_artboard(id, r);
    }
}

fn background(app: &mut PhotogonApp, ui: &mut Ui, id: LayerId, board: Artboard) {
    let mut now = board.background;
    let all = grounds(now);
    let chosen = all.iter().position(|g| g.1 == now).unwrap_or(3);
    ui.horizontal(|ui| {
        let label = ui.label("Background");
        ComboBox::from_id_salt("artboard-background")
            .selected_text(all[chosen].0)
            .show_ui(ui, |ui| {
                for (i, (name, color)) in all.into_iter().enumerate() {
                    if ui.selectable_label(i == chosen, name).clicked() {
                        now = color;
                    }
                }
            })
            .response
            .labelled_by(label.id);
    });
    if let Some(color) = &mut now {
        widgets::color(ui, "Background color", color);
    }
    if now != board.background
        && let Some(tab) = app.tab_mut()
    {
        tab.begin_gesture("Artboard Background");
        if let Some(b) = tab
            .doc
            .layer_mut(id)
            .and_then(|l| l.props.artboard.as_mut())
        {
            b.background = now;
        }
    }
}
