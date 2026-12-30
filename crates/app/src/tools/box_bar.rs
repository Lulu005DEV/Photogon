//! The options bars of the Frame and Artboard tools.

use egui::{ComboBox, DragValue, Ui};

use super::board_parts::{BoardSize, SIZES, active_board};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};

pub fn frame(app: &mut PhotogonApp, ui: &mut Ui) {
    let round = &mut app.tools.options.frame_round;
    if icons::button(ui, Icon::Frame, "Rectangle frame", !*round, 24.0).clicked() {
        *round = false;
    }
    if icons::button(ui, Icon::FrameEllipse, "Ellipse frame", *round, 24.0).clicked() {
        *round = true;
    }
    crate::widgets::hint(ui, "Drag to draw. Click a picture to move it in its frame");
}

fn number(ui: &mut Ui, label: &str, value: &mut u32) -> bool {
    let name = ui.label(label);
    let drag = DragValue::new(value).range(1..=30_000).suffix(" px");
    let r = ui.add(drag).labelled_by(name.id);
    r.drag_stopped() || r.lost_focus() || r.changed() && !r.dragged() && !r.has_focus()
}

/// With an artboard picked the size is its own; otherwise it is that of the
/// next one.
pub fn artboard(app: &mut PhotogonApp, ui: &mut Ui) {
    let board = app
        .tab()
        .and_then(|t| Some((active_board(t)?, t.doc.artboard(active_board(t)?)?)));
    let held = ui.scope_id().with("artboard-size");
    let real = board.map_or(app.tools.options.board, |(_, b)| {
        super::board_parts::BoardSize { w: b.w, h: b.h }
    });
    // What is being typed, until it is done.
    let mut size = ui
        .data(|d| d.get_temp::<(BoardSize, BoardSize)>(held))
        .filter(|t| t.0 == real)
        .map_or(real, |t| t.1);
    let mut done = false;
    ui.label("Size");
    let known = SIZES.iter().find(|s| (s.1, s.2) == (size.w, size.h));
    let list = ComboBox::from_id_salt("artboard-sizes")
        .selected_text(known.map_or("Custom", |s| s.0))
        .width(130.0)
        .height(420.0)
        .show_ui(ui, |ui| {
            for &(name, w, h) in SIZES {
                let label = format!("{name}  {w} × {h}");
                let on = (size.w, size.h) == (w, h);
                if ui.selectable_label(on, label).clicked() {
                    (size.w, size.h) = (w, h);
                    done = true;
                }
            }
        });
    list.response.widget_info(|| {
        let name = "Artboard size";
        egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name)
    });
    done |= number(ui, "W", &mut size.w);
    if icons::button(ui, Icon::Swap, "Swap width and height", false, 22.0).clicked() {
        (size.w, size.h) = (size.h, size.w);
        done = true;
    }
    done |= number(ui, "H", &mut size.h);
    if done && size != real {
        ui.data_mut(|d| d.remove::<(BoardSize, BoardSize)>(held));
        app.tools.options.board = size;
        if let Some((id, b)) = board
            && let Some(tab) = app.tab_mut()
        {
            let to = photogon_core::IRect::new(b.x, b.y, size.w as i32, size.h as i32);
            tab.set_artboard(id, to);
        }
    } else {
        ui.data_mut(|d| d.insert_temp(held, (real, size)));
    }
    ui.separator();
    let label = "Add New Artboard";
    let can = app.tab().is_some() && app.preview.is_none();
    if ui.add_enabled(can, egui::Button::new(label)).clicked() {
        let rect = app.tab().map(|t| t.doc.next_artboard(size.w, size.h));
        if let Some(rect) = rect {
            super::boarding::add(app, rect);
        }
    }
    crate::widgets::hint(ui, "Drag to draw one. + adds one beside, with Alt a copy");
}
