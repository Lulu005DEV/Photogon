//! The brush picker: size, hardness and every brush, in a small window at
//! the pointer (right-click) or under its button in the options bar.

use crate::widgets::Slider;
use egui::{
    Align2, Area, Color32, Context, FontId, Frame, Id, Image, Key, LayerId, Order, Pos2, Rect,
    ScrollArea, Sense, Ui, pos2, vec2,
};

use super::{EraserMode, Tool};
use crate::app::PhotogonApp;
use crate::panels::{brush_grid, brush_preview::tip_now};
use crate::theme;

#[derive(Clone, Copy)]
pub struct Picker {
    at: Pos2,
    /// The pass it opened in: the click that opened it must not close it.
    since: u64,
}

/// True for the tools whose right-click opens the picker. The Block eraser
/// has a size of its own.
pub fn offered(app: &mut PhotogonApp) -> bool {
    let block =
        app.tools.current == Tool::Eraser && app.tools.options.erasers.mode == EraserMode::Block;
    !block && app.transform.is_none() && app.tools.brush_mut().is_some()
}

pub fn open(app: &mut PhotogonApp, ctx: &Context, at: Pos2) {
    let since = ctx.cumulative_pass_nr();
    ctx.move_to_top(LayerId::new(Order::Foreground, Id::unique("brush-picker")));
    app.tools.picker = Some(Picker { at, since });
}

/// The button in the options bar: the tip in hand and its size.
pub fn button(app: &mut PhotogonApp, ui: &mut Ui) {
    if !offered(app) {
        return;
    }
    let images = app.tools.images.clone();
    let Some(brush) = app.tools.brush_mut().map(|b| *b) else {
        return;
    };
    let (rect, response) = ui.allocate_exact_size(vec2(54.0, 26.0), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, "Brush Picker"));
    let fill = if response.hovered() || app.tools.picker.is_some() {
        theme::hover()
    } else {
        theme::raised()
    };
    ui.painter().rect_filled(rect, 4.0, fill);
    let picture =
        Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(20.0, 20.0));
    ui.painter()
        .rect_filled(picture, 2.0, Color32::from_gray(235));
    let tip = tip_now(ui.ctx(), &brush, &images);
    Image::new((tip, picture.size())).paint_at(ui, picture);
    ui.painter().text(
        pos2(rect.right() - 6.0, rect.center().y),
        Align2::RIGHT_CENTER,
        format!("{:.0}", brush.size),
        FontId::proportional(12.0),
        theme::text(),
    );
    if response.clicked() {
        if app.tools.picker.is_some() {
            app.tools.picker = None;
        } else {
            open(app, ui.ctx(), rect.left_bottom() + vec2(0.0, 6.0));
        }
    }
    response.on_hover_text("Brush size, hardness and presets");
}

/// Draws the picker if it is open.
pub fn show(app: &mut PhotogonApp, ctx: &Context) {
    let Some(picker) = app.tools.picker else {
        return;
    };
    if !offered(app) {
        app.tools.picker = None;
        return;
    }
    let area = Area::new(Id::unique("brush-picker"))
        .order(Order::Foreground)
        .fixed_pos(picker.at)
        .constrain(true)
        .show(ctx, |ui| {
            Frame::popup(ui.style()).show(ui, |ui| body(app, ui))
        });
    let done = area.inner.inner;
    let fresh = ctx.cumulative_pass_nr() <= picker.since + 1;
    // A press outside closes it when the button comes up, so that the same
    // press does not paint as well.
    let outside = ctx.input(|i| {
        i.pointer.any_released()
            && i.pointer
                .press_origin()
                .or(i.pointer.latest_pos())
                .is_some_and(|p| !area.response.rect.contains(p))
    });
    if done || (outside && !fresh) {
        app.tools.picker = None;
    }
}

fn body(app: &mut PhotogonApp, ui: &mut Ui) -> bool {
    ui.set_width(292.0);
    let pencil = app.tools.current == Tool::Pencil;
    let Some(brush) = app.tools.brush_mut() else {
        return true;
    };
    ui.spacing_mut().slider_width = 170.0;
    ui.horizontal(|ui| {
        let label = ui.label("Size:");
        let slider = Slider::new(&mut brush.size, 1.0..=2000.0)
            .logarithmic(true)
            .fixed_decimals(0)
            .suffix(" px");
        ui.add(slider).labelled_by(label.id);
    });
    // The Pencil has no soft edge to set.
    if !pencil {
        ui.horizontal(|ui| {
            let label = ui.label("Hardness:");
            let mut shown = brush.hardness * 100.0;
            let slider = Slider::new(&mut shown, 0.0..=100.0)
                .fixed_decimals(0)
                .suffix("%");
            if ui.add(slider).labelled_by(label.id).changed() {
                brush.hardness = shown / 100.0;
            }
        });
    }
    ui.separator();
    let picked = ScrollArea::vertical()
        .id_salt("brush-picker-list")
        .max_height(260.0)
        .auto_shrink([false, false])
        .show(ui, |ui| brush_grid::show(app, ui, "picker"))
        .inner;
    let mut done = false;
    if let Some((preset, twice)) = picked {
        app.use_preset(&preset);
        app.status = format!("{} chosen.", preset.name);
        done = twice;
    }
    done
}

/// Escape closes the picker. True if it was open.
pub fn escape(app: &mut PhotogonApp, key: Key) -> bool {
    key == Key::Escape && app.tools.picker.take().is_some()
}
