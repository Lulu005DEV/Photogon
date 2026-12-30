//! The status bar: zoom, document facts, pointer position and background work.

use crate::widgets::Slider;
use egui::{DragValue, Sense, Ui};
use photogon_core::select;

use crate::app::PhotogonApp;
use crate::canvas::view::{MAX_ZOOM, MIN_ZOOM};

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.horizontal_centered(|ui| {
        let busy = app.jobs.current().map(str::to_owned);
        let hover = app.tools.hover;
        if let Some(tab) = app.tabs.get_mut(app.current) {
            let mut percent = f64::from(tab.view.zoom * 100.0);
            let range = f64::from(MIN_ZOOM * 100.0)..=f64::from(MAX_ZOOM * 100.0);
            // Click the number to type an exact zoom.
            let typed = DragValue::new(&mut percent)
                .range(range.clone())
                .speed(1.0)
                .suffix("%")
                .max_decimals(1);
            let mut changed = ui.add(typed).on_hover_text("Zoom (type a value)").changed();
            let mut slider_value = percent;
            let slider = Slider::new(&mut slider_value, range)
                .logarithmic(true)
                .show_value(false);
            let moved = ui.add(slider);
            moved
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Zoom slider"));
            if moved.changed() {
                percent = slider_value;
                changed = true;
            }
            if changed {
                let center = tab.view.area.center();
                tab.view.zoom_at(center, percent as f32 / 100.0);
            }
            ui.separator();
            ui.weak(format!("{} × {} px", tab.doc.width, tab.doc.height));
            ui.separator();
            ui.weak(tab.doc.info.mode.short())
                .on_hover_text("Color mode (Image > Mode)");
            ui.separator();
            ui.weak(format!("{} bit", tab.doc.depth.bits()))
                .on_hover_text("Bits per channel (Image > Mode)");
            if tab.doc.is_light() {
                exposure(ui, &mut tab.proof.exposure);
            }
            ui.separator();
            let count = tab.doc.layer_count();
            ui.weak(format!(
                "{count} layer{}",
                if count == 1 { "" } else { "s" }
            ));
            ui.separator();
            ui.weak(format!(
                "{} in tiles",
                bytes(tab.doc.layers().map(|l| l.stored_bytes()).sum())
            ))
            .on_hover_text("Uncompressed pixel memory of all layers and masks");
            if tab.proof.aids.quick_mask {
                ui.separator();
                ui.colored_label(crate::theme::accent(), "Quick Mask")
                    .on_hover_text("Press Q to leave. Paint black to protect, white to select.");
            }
            if let Some(rect) = select::bounds(&tab.doc) {
                ui.separator();
                ui.weak(format!("Selection {} × {}", rect.w, rect.h));
            }
            if let Some((x, y)) = hover {
                ui.separator();
                ui.weak(format!("{}, {}", x.floor(), y.floor()));
            }
            ui.separator();
        }
        match busy {
            Some(label) => {
                crate::widgets::busy(ui);
                ui.label(label);
            }
            None => {
                fade(ui, &mut app.status);
                ui.weak(crate::settings::keys(&app.status));
            }
        }
    });
}

/// How bright a 32-bit picture is shown, in stops. It does not change it.
fn exposure(ui: &mut Ui, stops: &mut f32) {
    ui.separator();
    let tip = "Shows more of a 32-bit picture's highlights or shadows. \
               The picture stays as it is. Double-click to go back to 0.";
    let slider = Slider::new(stops, -20.0..=20.0).show_value(false);
    let moved = ui.add(slider).on_hover_text(tip);
    moved.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Slider, true, "Exposure of the view")
    });
    // The slider itself only knows drags.
    let clicks = ui.interact(moved.rect, moved.id.with("clicks"), Sense::click());
    if clicks.double_clicked() {
        *stops = 0.0;
    }
    ui.add(
        DragValue::new(stops)
            .range(-20.0..=20.0)
            .speed(0.05)
            .fixed_decimals(2),
    )
    .on_hover_text("Exposure of the view, in stops");
}

/// How long a message stays, in seconds.
const STAYS: f64 = 8.0;

/// Takes a message away once it has been there long enough to read.
fn fade(ui: &Ui, status: &mut String) {
    let id = egui::Id::unique("status-shown-since");
    let now = ui.input(|i| i.time);
    let known: Option<(String, f64)> = ui.data(|d| d.get_temp(id));
    let since = match known {
        Some((text, since)) if text == *status => since,
        _ => {
            ui.data_mut(|d| d.insert_temp(id, (status.clone(), now)));
            now
        }
    };
    if status.is_empty() {
        return;
    }
    if now - since >= STAYS {
        status.clear();
    } else {
        let left = std::time::Duration::from_secs_f64(STAYS - (now - since) + 0.05);
        ui.ctx().request_repaint_after(left);
    }
}

/// "12.3 MB", "812 KB".
pub fn bytes(count: usize) -> String {
    let mb = count as f64 / (1024.0 * 1024.0);
    if mb >= 1.0 {
        format!("{mb:.1} MB")
    } else {
        format!("{} KB", count / 1024)
    }
}
