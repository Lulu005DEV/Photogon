//! The marks at the right of a row: linked, styled, locked.

use egui::{Response, Sense, Ui, vec2};
use photogon_core::doc::Row;

use super::drag;
use super::info::Info;
use crate::app::PhotogonApp;
use crate::dialogs::EffectKind;
use crate::icons::{self, Icon};
use crate::theme;

/// Draws the marks from the right. Gives back the style mark's response, for
/// the right-click menu.
pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, row: Row, info: &Info) -> Option<Response> {
    lock(app, ui, row, info);
    let mut styled = None;
    if info.styled || info.filtered {
        let open = app.tab().is_some_and(|t| t.fx.is_open(row.id));
        let what = if info.styled {
            "effects"
        } else {
            "smart filters"
        };
        let arrow = if open { Icon::Up } else { Icon::Down };
        let tip = if open {
            format!("Hide the {what} of {}", info.name)
        } else {
            format!("Show the {what} of {}", info.name)
        };
        if icons::button(ui, arrow, &tip, false, 16.0).clicked()
            && let Some(tab) = app.tab_mut()
        {
            tab.fx.toggle(row.id);
        }
        if info.styled {
            styled = Some(style_mark(app, ui, row, info));
        }
        if info.filtered {
            filter_mark(ui, info);
        }
    }
    if info.link != 0
        && icons::button(ui, Icon::Link, "Select linked layers", false, 18.0).clicked()
        && let Some(tab) = app.tab_mut()
    {
        tab.chosen = tab.doc.with_links(&[row.id]);
        tab.doc.active = Some(row.id);
    }
    styled
}

/// The fx mark. A double-click opens Layer Style; dragging it moves the style.
fn style_mark(app: &mut PhotogonApp, ui: &mut Ui, row: Row, info: &Info) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click_and_drag());
    let label = format!("Style of {}", info.name);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let color = if response.hovered() {
        theme::accent()
    } else {
        theme::text()
    };
    icons::paint(ui.painter(), rect.shrink(2.0), Icon::Effects, color);
    let first = app
        .tab()
        .and_then(|t| t.doc.layer(row.id))
        .and_then(|l| EffectKind::first_of(&l.props.effects));
    if response.double_clicked() {
        app.style_layer(row.id, first);
    }
    drag::style(&response, row.id, None);
    response.on_hover_text(
        "Double-click opens Layer Style\n\
         Drag onto another layer to move the style (Alt copies), or onto the bin",
    )
}

/// Says that the layer has smart filters.
fn filter_mark(ui: &mut Ui, info: &Info) {
    let (rect, response) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
    let tip = format!("{} has smart filters", info.name);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &tip));
    icons::paint(ui.painter(), rect.shrink(2.5), Icon::Blend, theme::text());
    response.on_hover_text(tip);
}

fn lock(app: &mut PhotogonApp, ui: &mut Ui, row: Row, info: &Info) {
    let tip = match (info.background, info.locks.any(), info.locks.all()) {
        (true, ..) => "Background: click to make it an ordinary layer",
        (_, _, true) => "Locked: click to unlock",
        (_, true, _) => "Partly locked: click to lock all",
        _ => return,
    };
    if !icons::button(ui, Icon::Lock, tip, false, 18.0).clicked() {
        return;
    }
    let Some(tab) = app.tab_mut() else {
        return;
    };
    if info.background {
        tab.edit("Layer from Background", |doc| {
            doc.layer_from_background("Layer 0");
        });
        return;
    }
    let on = !info.locks.all();
    tab.edit("Layer Lock", |doc| {
        if let Some(l) = doc.layer_mut(row.id) {
            l.props.locks.set_all(on);
        }
    });
}
