//! The document view: textures, navigation and pointer input.

pub mod ants;
mod birds_eye;
pub mod cache;
mod cache_ask;
mod cache_draw;
pub mod checker;
pub mod compare;
pub mod cursors;
mod extras;
mod glide;
pub mod guide_drag;
mod guide_lines;
mod look;
pub(crate) mod navigate;
pub mod notice;
mod on_image;
pub mod on_screen;
pub mod pane;
pub(crate) mod picture;
mod pins;
pub mod readout;
mod render_work;
pub mod renderer;
mod right_click;
mod rulers;
mod scroll_bars;
pub mod split;
mod start;
pub mod task_bar;
pub mod ticks;
pub(crate) mod turned;
pub mod view;
#[cfg(test)]
mod view_tests;

use egui::{Sense, Ui};

use crate::app::PhotogonApp;
use crate::workspace::carry_over;
use crate::workspace::screen::ScreenMode;
use crate::{theme, tools};

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let outer = ui.available_rect_before_wrap();
    // The rulers need an upright picture, so a turned view hides them.
    // With a second pane the rulers would only fit one of them.
    let rulers = app.settings.guides.rulers
        && app.workspace.windows.split.is_none()
        && app.tab().is_some_and(|t| t.view.is_plain() && !t.detached);
    let area = rulers::inner(outer, rulers);
    let (area, second) = split::areas(app, area);
    let response = ui.allocate_rect(area, Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Canvas"));
    let painter = ui.painter_at(area);
    let ground = match app.workspace.screen.mode {
        ScreenMode::Full => egui::Color32::BLACK,
        _ => theme::surround(),
    };
    painter.rect_filled(area, 0.0, ground);
    let ppp = ui.ctx().pixels_per_point();
    let current = app.current;
    let Some(tab) = app.tabs.get_mut(current) else {
        start::show(app, ui, area);
        return;
    };
    if tab.detached && !app.workspace.windows.in_own_window {
        painter.rect_filled(area, 0.0, theme::surround());
        split::detached_notice(app, ui, area);
        return;
    }
    if std::mem::take(&mut app.workspace.screen.hold_still) && tab.view.area.is_positive() {
        let by = area.center() - tab.view.area.center();
        tab.view.center += tab.view.moved(by);
    }
    tab.view.area = area;
    tab.view.pixels_per_point = ppp;
    if tab.view.fit_pending {
        tab.view.fit(tab.doc.width, tab.doc.height);
    }
    if let Some((size, at)) = tab.view.look_at
        && size == (tab.doc.width, tab.doc.height)
    {
        (tab.view.center, tab.view.look_at) = (at, None);
    }
    let size = (tab.doc.width, tab.doc.height);
    // The view's own tools draw nothing, so Space and the drag are theirs.
    let drawing = app.tools.pressed && !app.tools.current.moves_view();
    // Full screen lets the picture be put anywhere, as does a panel that is
    // only out for a moment.
    let screen = &app.workspace.screen;
    let free = screen.mode.is_full_screen() || screen.peek.contains(&true);
    let prefs = (&app.settings.view, drawing, app.tools.options.zoom_out);
    // While comparing, a drag moves the picture whatever the tool.
    let comparing = app.workspace.compare.as_ref();
    let tool = match app.tools.current {
        t if t.moves_view() || comparing.is_none_or(|c| c.tab != tab.id) => t,
        _ => tools::Tool::Hand,
    };
    let gliding = app.settings.view.animated_zoom;
    let from_above = (tool == tools::Tool::Hand || tab.view.birds_eye.is_some())
        && birds_eye::input(ui, &response, &mut tab.view, size, gliding);
    if !from_above {
        navigate::apply(ui, &response, &mut tab.view, tool, size, prefs, free);
    }
    let view = tab.view;
    let tab_id = tab.id;
    let comparing = compare::input(
        app.workspace.compare.as_mut(),
        tab_id,
        ui,
        (area, &response),
    );
    let on_handle =
        pins::input(app, ui, &response, view) || guide_drag::input(app, ui, &response, view);
    let resizing = tools::brush_drag::input(app, ui, &response, view);
    let carried = carry_over::over_canvas(app, ui, view);
    let panning = navigate::is_panning(ui, app.tools.current, drawing);
    let adjusting = !panning && !on_handle && on_image::input(app, ui, &response, view);
    let busy =
        adjusting || carried || on_handle || comparing || resizing || app.tools.picker.is_some();
    let hover = response.hovered().then_some(app.tools.hover).flatten();
    app.run_finder(ui.ctx(), hover.filter(|_| !busy && !panning));
    if !busy && !panning {
        tools::canvas_input(app, ui, &response, view);
        app.keep_up(ui.ctx());
        carry_over::lift(app, ui.ctx());
    }
    right_click::show(app, ui, &response, view);
    let Some(tab) = app.tabs.get_mut(current) else {
        return;
    };
    let size = (tab.doc.width, tab.doc.height);
    let boards = picture::boards(&tab.doc);
    picture::paint(&painter, view, &app.checker, &tab.cache, (size, &boards));
    if let Some(c) = app.workspace.compare.as_ref().filter(|c| c.tab == tab.id) {
        compare::draw(&painter, area, view, &app.checker, c, &tab.opened);
    }
    tab.ants.update(tab.doc.selection.as_ref());
    // In Quick Mask the red over the picture says what is selected.
    let masking = tab.proof.aids.quick_mask;
    if !masking && app.settings.guides.shows(|s| s.selection_edges) {
        tab.ants.draw(&painter, view);
    }
    birds_eye::draw(ui, &painter, view);
    extras::draw(app, &painter, view);
    guide_lines::draw(app, &painter, view);
    app.draw_finder(&painter, view);
    tools::marked::draw(app, &painter, view);
    tools::overlay::draw(app, ui, &painter, view, response.hovered());
    cursors::draw(app, ui, &painter, view, response.hovered() && !busy);
    pins::draw(app, &painter, view);
    task_bar::show(app, ui, view, area);
    crate::transforming::overlay(app, &painter, view);
    crate::transforming::controls::draw(app, &painter, view);
    readout::draw(app, ui, &painter);
    let bars = app.workspace.screen.status_bar() && app.workspace.windows.split.is_none();
    if bars && let Some(tab) = app.tabs.get_mut(current) {
        scroll_bars::show(ui, &mut tab.view, (tab.doc.width, tab.doc.height), area);
    }
    notice::draw(app, ui, area);
    if rulers {
        rulers::show(app, ui, outer, view);
    }
    if let Some(rect) = second {
        split::show_second(app, ui, rect);
        split::mark_front(ui, area);
    }
}
