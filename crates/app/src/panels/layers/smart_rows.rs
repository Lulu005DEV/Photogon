//! The filters of a smart object, listed under it as effects are: one switch
//! for all of them with their mask, and for each its own switch, settings
//! and blending. The filter that is applied last is on top.

use egui::{Rect, Response, Sense, Ui, pos2, vec2};
use photogon_core::LayerId;
use photogon_core::doc::{Row, SmartFilter, SmartSpec};

use super::cells::{self, About};
use super::effects::{HEIGHT, Line, line};
use super::info::Face;
use super::row::INDENT;
use super::smart_drag::{Spot, carry, spec};
use super::smart_menu::{change, menu, open_blend};
use crate::app::PhotogonApp;
use crate::commands::Command as C;
use crate::commands::smart::title_of;
use crate::icons::{self, Icon};
use crate::session::Tab;
use crate::theme;

/// The lines under `row`, if it has filters and its list is open.
pub(super) fn rows(app: &mut PhotogonApp, ui: &mut Ui, row: Row, out: &mut Vec<Spot>) {
    let id = row.id;
    let Some(tab) = app.tab().filter(|t| t.fx.is_open(id)) else {
        return;
    };
    let Some(spec) = spec(tab, id).filter(|s| !s.filters.is_empty()).cloned() else {
        return;
    };
    let name = tab
        .doc
        .layer(id)
        .map(|l| l.props.name.clone())
        .unwrap_or_default();
    let indent = row.depth as f32 * INDENT + 20.0;
    out.push(head(app, ui, id, &name, &spec, indent));
    for (i, f) in spec.filters.iter().enumerate().rev() {
        out.push(one(app, ui, (id, i), &name, f, !spec.filters_off, indent));
    }
}

fn head(
    app: &mut PhotogonApp,
    ui: &mut Ui,
    id: LayerId,
    name: &str,
    spec: &SmartSpec,
    indent: f32,
) -> Spot {
    let all = Line {
        text: "Smart Filters".into(),
        on: !spec.filters_off,
        live: true,
        indent,
        height: HEIGHT,
        room: 0.0,
    };
    let ctx = ui.ctx().clone();
    let tab = app.tabs.get(app.current);
    let size = tab.map_or((1, 1), |t| (t.doc.width, t.doc.height));
    let layer = tab.and_then(|t| t.doc.layer(id));
    let mask = layer.and_then(|l| app.thumbnails.filter_mask(&ctx, l, size));
    let thumbs = app.settings.panels.thumbs.points();
    let picture = mask.as_ref().map(|t| t.resolution_vec2() / 2.0);
    let all = match picture {
        Some(p) => Line {
            height: (p.y + 6.0).max(HEIGHT),
            room: p.x + 6.0,
            ..all
        },
        None => all,
    };
    let (clicked, response) = line(ui, (id.0, 1000), name, &all);
    if clicked {
        act(app, &ctx, id, C::SmartFiltersToggle);
    }
    if let Some(texture) = mask {
        let at = Rect::from_min_size(
            response.rect.left_center() + vec2(4.0, -texture.resolution_vec2().y / 4.0),
            texture.resolution_vec2() / 2.0,
        );
        let about = About {
            label: format!("Edit filter mask of {name}"),
            hint: "\nShift-click turns it off, Alt-click shows it, Ctrl-click loads it",
            target: app.tab().and_then(Tab::filter_mask_target) == Some(id),
        };
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(at).id_salt(("fm", id.0)));
        let cell = cells::cell(&mut inner, thumbs, &Face::Picture(texture), &about);
        if spec.filter_mask.off {
            cells::cross(ui, cell.rect);
        }
        mask_click(app, ui, &cell, id);
        cell.context_menu(|ui| menu(app, ui, id, None));
    }
    carry(&response, id, None);
    pick(app, &response, id);
    response.context_menu(|ui| menu(app, ui, id, None));
    Spot {
        layer: id,
        index: None,
        rect: response.rect,
    }
}

/// The same clicks as on a layer's own mask.
fn mask_click(app: &mut PhotogonApp, ui: &Ui, response: &Response, id: LayerId) {
    let held = ui.input(|i| i.modifiers);
    if !response.clicked() {
        return;
    }
    let ctx = ui.ctx().clone();
    if held.shift && !held.alt && !held.command {
        return act(app, &ctx, id, C::FilterMaskToggle);
    }
    let Some(tab) = app.tab_mut() else {
        return;
    };
    if held.command {
        tab.edit("Load Selection", |doc| {
            let mask = doc.layer(id).and_then(|l| {
                let (dx, dy) = l.props.offset;
                let plane = l.filter_mask()?;
                Some(photogon_core::transform::shift_plane(plane, dx, dy))
            });
            doc.selection = mask.map(|m| photogon_core::select::bounded(m, doc.canvas()));
        });
        return;
    }
    tab.doc.active = Some(id);
    tab.chosen = vec![id];
    tab.paint_filter_mask(id);
    let aids = &mut tab.proof.aids;
    let view = match (held.alt, held.shift) {
        (true, true) => &mut aids.mask_overlay,
        (true, false) => &mut aids.mask_alone,
        _ => return,
    };
    *view = if *view == Some(id) { None } else { Some(id) };
}

fn one(
    app: &mut PhotogonApp,
    ui: &mut Ui,
    (id, i): (LayerId, usize),
    name: &str,
    f: &SmartFilter,
    live: bool,
    indent: f32,
) -> Spot {
    let l = Line {
        text: title_of(&f.work).to_owned(),
        on: f.enabled,
        live,
        indent: indent + 14.0,
        height: HEIGHT,
        room: 0.0,
    };
    let (clicked, response) = line(ui, (id.0, 1001 + i), name, &l);
    let ctx = ui.ctx().clone();
    if clicked {
        change(app, id, "Smart Filter Visibility", |list| {
            list[i].enabled = !list[i].enabled;
        });
    }
    if response.double_clicked() {
        app.edit_smart_filter(&ctx, id, i);
    }
    // How it blends, at the right end.
    let at = Rect::from_center_size(
        pos2(response.rect.right() - 14.0, response.rect.center().y),
        vec2(18.0, HEIGHT),
    );
    let blend = ui.interact(
        at,
        ui.scope_id().with(("fm-blend", id.0, i)),
        Sense::click(),
    );
    let tip = format!("Blending of {}", l.text);
    blend.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
    let color = if blend.hovered() {
        theme::accent()
    } else {
        theme::text_dim()
    };
    let shape = Rect::from_center_size(at.center(), vec2(14.0, 14.0));
    icons::paint(ui.painter(), shape, Icon::Blend, color);
    let blend = blend.on_hover_text(format!("{tip}\nDouble-click to change it"));
    if blend.double_clicked() {
        open_blend(app, id, i);
    }
    carry(&response, id, Some(i));
    pick(app, &response, id);
    response.context_menu(|ui| menu(app, ui, id, Some((i, f))));
    Spot {
        layer: id,
        index: Some(i),
        rect: response.rect,
    }
}

/// A click on any of the lines picks the layer.
fn pick(app: &mut PhotogonApp, response: &Response, id: LayerId) {
    if (response.clicked() || response.secondary_clicked())
        && let Some(tab) = app.tab_mut()
    {
        tab.doc.active = Some(id);
        tab.chosen = vec![id];
    }
}

fn act(app: &mut PhotogonApp, ctx: &egui::Context, id: LayerId, command: C) {
    if let Some(tab) = app.tab_mut() {
        tab.doc.active = Some(id);
        tab.chosen = vec![id];
    }
    app.run(ctx, command);
}
