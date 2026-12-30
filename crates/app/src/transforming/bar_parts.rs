//! The mode list, the interpolation list and the reference point of the
//! transform bar.

use egui::{Color32, ComboBox, Rect, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};
use photogon_core::transform::{Kernel, Quality};

use super::{Mode, refresh};
use crate::app::PhotogonApp;
use crate::theme;

/// What the bar and the menu remember between transforms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TransformOptions {
    /// Width and height keep their proportions.
    pub link: bool,
    /// The reference point is drawn and can be dragged.
    pub pivot: bool,
    /// The Move tool and the selection tools show the handles all the time.
    pub controls: bool,
    /// Handles taken with a selection tool change the picture inside the
    /// selection, too, not only its outline.
    pub with_picture: bool,
}

impl Default for TransformOptions {
    fn default() -> Self {
        Self {
            link: true,
            pivot: false,
            controls: true,
            with_picture: false,
        }
    }
}

const METHODS: [(Quality, &str); 6] = [
    (Quality::Nearest, "Nearest Neighbor"),
    (Quality::Final, "Bilinear"),
    (Quality::Scale(Kernel::Bicubic), "Bicubic"),
    (Quality::Scale(Kernel::Smoother), "Bicubic Smoother"),
    (Quality::Scale(Kernel::Sharper), "Bicubic Sharper"),
    (Quality::Automatic, "Bicubic Automatic"),
];

/// The 3 by 3 grid of reference points, row by row.
const SPOTS: [&str; 9] = [
    "top left",
    "top",
    "top right",
    "left",
    "center",
    "right",
    "bottom left",
    "bottom",
    "bottom right",
];

/// The tick box that shows the reference point, and the grid that places it:
/// the part of the box that stays still while it is turned or scaled.
pub(super) fn pivot_grid(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(s) = &mut app.transform else {
        return;
    };
    let shown = &mut app.tools.options.transform.pivot;
    let tick = ui.checkbox(shown, "");
    let on = *shown;
    let name = "Show reference point";
    tick.widget_info(|| WidgetInfo::selected(egui::Role::CheckBox, true, on, name));
    if tick.on_hover_text(name).changed() && !on {
        s.pivot = egui::Vec2::ZERO;
    }
    let side = 27.0;
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    let cell = side / 3.0;
    let color = if on { theme::text() } else { theme::text_dim() };
    let line = Stroke::new(1.0, color.gamma_multiply(0.45));
    let mids = [rect.top() + cell / 2.0, rect.bottom() - cell / 2.0];
    let frame = Rect::from_min_max(
        pos2(rect.left() + cell / 2.0, mids[0]),
        pos2(rect.right() - cell / 2.0, mids[1]),
    );
    ui.painter()
        .rect_stroke(frame, 0.0, line, StrokeKind::Middle);
    for (k, name) in SPOTS.into_iter().enumerate() {
        let (i, j) = (k % 3, k / 3);
        let min = rect.min + vec2(i as f32, j as f32) * cell;
        let area = Rect::from_min_size(min, vec2(cell, cell));
        let spot = vec2(i as f32 - 1.0, j as f32 - 1.0);
        let here = s.pivot == spot;
        let response = ui.interact(area, ui.scope_id().with(("pivot", k)), Sense::click());
        let name = format!("Reference point: {name}");
        response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, here, &name));
        let dot = Rect::from_center_size(area.center(), vec2(5.0, 5.0));
        let fill = match (here, response.hovered()) {
            (true, _) if on => theme::accent(),
            (true, _) => color,
            (_, true) => theme::hover(),
            _ => Color32::TRANSPARENT,
        };
        ui.painter().rect_filled(dot, 0.0, theme::panel());
        ui.painter().rect_filled(dot, 0.0, fill);
        ui.painter()
            .rect_stroke(dot, 0.0, Stroke::new(1.0, color), StrokeKind::Middle);
        if response.on_hover_text(name).clicked() {
            s.pivot = spot;
            *shown = true;
        }
    }
}

pub(super) fn modes(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(s) = &mut app.transform else {
        return;
    };
    let was = s.mode;
    let name = |mode: Mode| match mode {
        Mode::Free => "Free Transform",
        other => Mode::ALL
            .iter()
            .find(|(m, _)| *m == other)
            .map_or("", |(_, n)| n),
    };
    ComboBox::from_id_salt("transform-mode")
        .selected_text(name(s.mode))
        .show_ui(ui, |ui| {
            for (mode, _) in Mode::ALL {
                if ui.selectable_label(s.mode == mode, name(mode)).clicked() {
                    s.change_mode(mode);
                }
            }
        })
        .response
        .on_hover_text("Transform mode");
    if was != s.mode {
        let ctx = ui.ctx().clone();
        refresh(app, &ctx);
    }
}

pub(super) fn method(ui: &mut Ui, quality: &mut Quality) {
    let label = METHODS
        .iter()
        .find(|(q, _)| q == quality)
        .map_or("Bicubic Automatic", |(_, name)| *name);
    ui.label("Interpolation");
    ComboBox::from_id_salt("transform-method")
        .selected_text(label)
        .show_ui(ui, |ui| {
            for (q, name) in METHODS {
                ui.selectable_value(quality, q, name);
            }
        })
        .response
        .on_hover_text("Interpolation");
}
