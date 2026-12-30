//! The foot of the tool strip: the foreground and background colors, then the
//! Quick Mask and Screen Mode buttons.

use egui::{Align2, Color32, FontId, Id, Popup, Rect, Sense, Stroke, Ui, pos2, vec2};
use photogon_core::color::{BLACK, Rgba8, WHITE};

use crate::app::PhotogonApp;
use crate::color_picker;
use crate::commands::Command;
use crate::dialogs::Dialog;
use crate::icons::{self, Icon};
use crate::theme;
use crate::workspace::screen::ScreenMode;

/// The height of the colors and the side of the two buttons under them. One
/// column stacks the buttons, so there everything is smaller.
fn sizes(one_column: bool) -> (f32, f32) {
    if one_column {
        (49.0, 20.0)
    } else {
        (56.0, 28.0)
    }
}

/// The height kept under the tools.
pub fn height(one_column: bool) -> f32 {
    let (colors, button) = sizes(one_column);
    let rows = if one_column { 3.0 } else { 2.0 };
    colors + 8.0 + rows * (button + 2.0)
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui, one_column: bool) {
    swatches(app, ui, one_column);
    let (_, size) = sizes(one_column);
    if one_column {
        ui.spacing_mut().item_spacing.y = 2.0;
        quick_mask(app, ui, size);
        screen_mode(app, ui, size);
        quick_compare(app, ui, size);
        return;
    }
    ui.horizontal(|ui| {
        quick_mask(app, ui, size);
        screen_mode(app, ui, size);
    });
    quick_compare(app, ui, size);
}

fn to32(c: Rgba8) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// "Foreground color" as it stands in the picker's title.
fn title_case(name: &str) -> String {
    name.replace("color", "Color")
}

fn swatch(ui: &mut Ui, rect: Rect, colour: &mut Rgba8, name: &str) {
    let response = ui.interact(rect, Id::NULL.with(("swatch", name)), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, to32(*colour));
    painter.rect_stroke(
        rect,
        2.0,
        Stroke::new(1.5, theme::text()),
        egui::StrokeKind::Inside,
    );
    if response.clicked() {
        let title = title_case(name);
        color_picker::open(ui.ctx(), response.id, &title, *colour, false);
    }
    color_picker::deliver(ui.ctx(), response.id, colour);
    response.on_hover_text(name);
}

/// Two overlapping squares, with the swap and default marks by them.
fn swatches(app: &mut PhotogonApp, ui: &mut Ui, one_column: bool) {
    let size = vec2(ui.available_width(), sizes(one_column).0);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let place =
        |x: f32, y: f32, side: f32| Rect::from_min_size(area.min + vec2(x, y), vec2(side, side));
    // One column has no room beside the swatches for the two marks.
    let (front, back, swap, reset) = if one_column {
        let (front, back) = (place(1.0, 16.0, 20.0), place(11.0, 28.0, 20.0));
        (front, back, place(17.0, 0.0, 15.0), place(0.0, 0.0, 15.0))
    } else {
        let (front, back) = (place(8.0, 12.0, 24.0), place(18.0, 24.0, 24.0));
        (front, back, place(44.0, 4.0, 18.0), place(2.0, 40.0, 16.0))
    };
    swatch(ui, back, &mut app.background, "Background color");
    swatch(ui, front, &mut app.foreground, "Foreground color");
    let mark = |ui: &mut Ui, rect: Rect, name: &str, text: &str| -> bool {
        let r = ui.interact(rect, Id::NULL.with(("mark", name)), Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if r.hovered() {
            ui.painter().rect_filled(rect, 3.0, theme::hover());
        }
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(11.0),
            theme::text(),
        );
        r.on_hover_text(name).clicked()
    };
    if mark(ui, swap, "Swap foreground and background (X)", "X") {
        std::mem::swap(&mut app.foreground, &mut app.background);
    }
    if mark(ui, reset, "Default foreground and background (D)", "D") {
        app.foreground = BLACK;
        app.background = WHITE;
    }
}

/// A click turns Quick Mask on or off; a double click opens its options.
fn quick_mask(app: &mut PhotogonApp, ui: &mut Ui, size: f32) {
    let on = app.tab().is_some_and(|t| t.proof.aids.quick_mask);
    ui.add_enabled_ui(app.tab().is_some(), |ui| {
        let tip = if on {
            "Leave Quick Mask (Q)"
        } else {
            "Edit in Quick Mask (Q)"
        };
        let button = icons::button(ui, Icon::QuickMask, tip, on, size);
        if button.double_clicked() {
            // The first click of the two may have turned it off.
            if !on {
                app.toggle_quick_mask();
            }
            app.dialog = Some(Dialog::QuickMask(app.settings.view.quick_mask));
        } else if button.clicked() {
            app.toggle_quick_mask();
        }
    });
}

fn quick_compare(app: &mut PhotogonApp, ui: &mut Ui, size: f32) {
    let on = app.workspace.compare.is_some();
    let tip = "Quick Compare: before and after";
    ui.add_enabled_ui(Command::QuickCompare.enabled(app), |ui| {
        if icons::button(ui, Icon::CompareAcross, tip, on, size).clicked() {
            let ctx = ui.ctx().clone();
            app.run(&ctx, Command::QuickCompare);
        }
    });
}

/// A click goes to the next screen mode; a right click lists the three.
fn screen_mode(app: &mut PhotogonApp, ui: &mut Ui, size: f32) {
    let mode = app.workspace.screen.mode;
    let tip = format!("Change Screen Mode (F): {}", mode.label());
    let on = mode != ScreenMode::Standard;
    let button = icons::button(ui, Icon::ScreenMode, &tip, on, size);
    let ctx = ui.ctx().clone();
    if button.clicked() {
        app.set_screen_mode(&ctx, mode.next());
    }
    let corner = button.rect.right_bottom() - vec2(4.0, 4.0);
    let mark = vec![
        corner,
        pos2(corner.x - 4.0, corner.y),
        pos2(corner.x, corner.y - 4.0),
    ];
    ui.painter().add(egui::Shape::convex_polygon(
        mark,
        theme::text_dim(),
        Stroke::NONE,
    ));
    Popup::context_menu(&button).show(|ui| {
        for m in ScreenMode::ALL {
            if ui.selectable_label(m == mode, m.label()).clicked() {
                app.set_screen_mode(&ctx, m);
                ui.close();
            }
        }
    });
}
