//! The effects of a styled layer, listed under it: one switch for all of them
//! and one for each.

use egui::{Rect, Response, Sense, Ui, pos2, vec2};
use photogon_core::LayerId;
use photogon_core::doc::{LayerEffects, Row};

use super::drag;
use super::row::{EYES, INDENT};
use crate::app::PhotogonApp;
use crate::dialogs::EffectKind;
use crate::icons::{self, Icon};
use crate::theme;

pub(super) const HEIGHT: f32 = 20.0;

pub(super) struct Line {
    pub text: String,
    pub on: bool,
    /// Its switch does something: single effects are greyed while all are off.
    pub live: bool,
    pub indent: f32,
    pub height: f32,
    /// Left free before the text, for a picture.
    pub room: f32,
}

/// One line. Gives back whether its eye was clicked, and the rest of it.
pub(super) fn line(ui: &mut Ui, salt: (u64, usize), of: &str, l: &Line) -> (bool, Response) {
    let size = vec2(ui.available_width(), l.height);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let x = rect.left() + EYES + l.indent;
    let eye = Rect::from_min_size(pos2(x, rect.top()), vec2(20.0, l.height));
    let body = Rect::from_min_max(pos2(eye.right(), rect.top()), rect.max);
    let id = ui.scope_id().with(("fx", salt));
    let switch = ui.interact(eye, id.with("eye"), Sense::click());
    let verb = if l.on { "Hide" } else { "Show" };
    let tip = format!("{verb} {} of {of}", l.text);
    switch.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, l.on, &tip));
    let response = ui.interact(body, id, Sense::click_and_drag());
    let label = format!("{} of {of}", l.text);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(body, 0.0, theme::raised());
    }
    let icon = if l.on { Icon::Eye } else { Icon::EyeOff };
    let color = match (l.on && l.live, switch.hovered()) {
        (_, true) => theme::text_strong(),
        (true, _) => theme::text(),
        _ => theme::text_dim().gamma_multiply(0.5),
    };
    let at = Rect::from_center_size(eye.center(), vec2(14.0, 14.0));
    icons::paint(painter, at, icon, color);
    painter.text(
        pos2(body.left() + 4.0 + l.room, body.center().y),
        egui::Align2::LEFT_CENTER,
        &l.text,
        egui::FontId::proportional(12.0),
        if l.live {
            theme::text()
        } else {
            theme::text_dim()
        },
    );
    (switch.on_hover_text(tip).clicked(), response)
}

/// Changes a layer's style as one undo step.
fn change(app: &mut PhotogonApp, id: LayerId, f: impl FnOnce(&mut LayerEffects)) {
    if let Some(tab) = app.tab_mut() {
        tab.edit("Layer Effect Visibility", |doc| {
            if let Some(l) = doc.layer_mut(id) {
                f(&mut l.props.effects);
            }
        });
    }
}

/// The lines under `row`, if its list is open.
pub(super) fn rows(app: &mut PhotogonApp, ui: &mut Ui, row: Row) {
    let Some(tab) = app.tab().filter(|t| t.fx.is_open(row.id)) else {
        return;
    };
    let Some(layer) = tab.doc.layer(row.id) else {
        return;
    };
    let (name, fx) = (layer.props.name.clone(), layer.props.effects.clone());
    if fx.is_empty() {
        return;
    }
    let indent = row.depth as f32 * INDENT + 20.0;
    let all = Line {
        text: "Effects".into(),
        on: !fx.hidden,
        live: true,
        indent,
        height: HEIGHT,
        room: 0.0,
    };
    let (clicked, response) = line(ui, (row.id.0, 0), &name, &all);
    if clicked {
        change(app, row.id, |fx| fx.hidden = !fx.hidden);
    }
    if response.double_clicked() {
        app.style_layer(row.id, EffectKind::first_of(&fx));
    }
    drag::style(&response, row.id, None);
    menu(app, &response, row.id);
    for (i, (kind, copy)) in EffectKind::list(&fx).into_iter().enumerate() {
        let one = Line {
            text: kind.name(copy, kind.count(&fx)),
            on: kind.enabled(&fx, copy),
            live: !fx.hidden,
            indent: indent + 14.0,
            height: HEIGHT,
            room: 0.0,
        };
        let (clicked, response) = line(ui, (row.id.0, i + 1), &name, &one);
        if clicked {
            change(app, row.id, |fx| kind.set_enabled(fx, copy, !one.on));
        }
        if response.double_clicked() {
            app.style_layer(row.id, Some((kind, copy)));
        }
        drag::style(&response, row.id, Some((kind, copy)));
        menu(app, &response, row.id);
    }
}

fn menu(app: &mut PhotogonApp, response: &Response, id: LayerId) {
    if (response.clicked() || response.secondary_clicked())
        && let Some(tab) = app.tab_mut()
    {
        tab.doc.active = Some(id);
        tab.chosen = vec![id];
    }
    response.context_menu(|ui| {
        use crate::commands::Command as C;
        crate::menus::items(app, ui, &[C::LayerStyle]);
        ui.separator();
        crate::menus::items(app, ui, &[C::CopyStyle, C::PasteStyle, C::ClearStyle]);
    });
}
