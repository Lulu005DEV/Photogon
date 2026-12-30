//! The Channels panel: the picture's own channels, then saved ones. A click
//! shows one alone and works on it, Ctrl+click selects what is light in it.

use egui::{Rect, Response, Sense, Ui, pos2, vec2};
use photogon_core::doc::{ChannelId, ChannelKind};
use photogon_core::mode::plates_for;
use photogon_core::select::SelectOp;

use super::channel_thumbs::{self, Shown};
use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::dialogs::{ChannelSource, CopyChannel, Dialog};
use crate::icons::{self, Icon};
use crate::panels::dock::to_the_right;
use crate::panels::sheets;
use crate::theme;

const SIDE: f32 = 26.0;
const ROW: f32 = 34.0;

/// What a row was asked for.
enum Ask {
    Show(Shown),
    Select(Shown, SelectOp),
    Copy(ChannelSource),
    Delete(ChannelId),
    Options(ChannelId),
    Eye(ChannelId),
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tab_mut() else {
        ui.weak("No document open.");
        return;
    };
    let mode = tab.main_doc().info.mode.clone();
    let several = sheets::has(tab.main_doc());
    if several {
        sheets::rows(tab, ui);
    }
    channel_thumbs::refresh(app, ui);
    let mut ask = None;
    if !several {
        let all = format!("{} composite", mode.short());
        row(app, ui, Shown::Picture, &all, &mut ask);
        for plate in plates_for(&mode) {
            row(app, ui, Shown::Plate(plate), plate.label(), &mut ask);
        }
    }
    let saved = app.tab().map(|t| t.main_doc().channels().to_vec());
    for channel in saved.unwrap_or_default() {
        let name = match channel.kind {
            ChannelKind::Alpha => channel.name,
            ChannelKind::Spot { .. } => format!("{} (spot)", channel.name),
        };
        row(app, ui, Shown::Saved(channel.id), &name, &mut ask);
    }
    if let Some(ask) = ask {
        answer(app, ask);
    }
}

/// Whether a row is the one that is on the canvas alone.
fn is_on(app: &PhotogonApp, what: Shown) -> bool {
    let Some(tab) = app.tab() else { return false };
    let open = tab.channel_edit.as_ref().map(|e| e.id);
    match what {
        Shown::Picture => open.is_none() && tab.proof.plate.is_none(),
        Shown::Plate(p) => open.is_none() && tab.proof.plate == Some(p),
        Shown::Saved(id) => open == Some(id),
    }
}

fn row(app: &PhotogonApp, ui: &mut Ui, what: Shown, name: &str, ask: &mut Option<Ask>) {
    let size = vec2(ui.available_width(), ROW);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let on = is_on(app, what);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    if on {
        ui.painter().rect_filled(rect, 4.0, theme::accent_deep());
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 4.0, theme::hover());
    }
    eye(app, ui, rect, what, name, ask);
    let picture = Rect::from_min_size(rect.min + vec2(28.0, 3.0), vec2(40.0, ROW - 6.0));
    channel_thumbs::draw(app, ui, picture, what);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let at = pos2(picture.right() + 8.0, rect.center().y);
    let clip = ui.painter().with_clip_rect(rect);
    clip.text(at, egui::Align2::LEFT_CENTER, name, font, theme::text());
    clicked(ui, response, what, ask);
}

fn clicked(ui: &Ui, response: Response, what: Shown, ask: &mut Option<Ask>) {
    let held = ui.input(|i| i.modifiers);
    if response.double_clicked()
        && let Shown::Saved(id) = what
    {
        *ask = Some(Ask::Options(id));
    } else if response.clicked() && held.command {
        let op = match (held.shift, held.alt) {
            (true, true) => SelectOp::Intersect,
            (true, _) => SelectOp::Add,
            (_, true) => SelectOp::Subtract,
            _ => SelectOp::Replace,
        };
        *ask = Some(Ask::Select(what, op));
    } else if response.clicked() {
        *ask = Some(Ask::Show(what));
    }
    let source = match what {
        Shown::Picture => None,
        Shown::Plate(p) => Some(ChannelSource::Plate(p)),
        Shown::Saved(id) => Some(ChannelSource::Saved(id)),
    };
    let Some(source) = source else { return };
    response.context_menu(|ui| {
        if ui.button("Duplicate Channel…").clicked() {
            *ask = Some(Ask::Copy(source));
            ui.close();
        }
        if let ChannelSource::Saved(id) = source
            && ui.button("Delete Channel").clicked()
        {
            *ask = Some(Ask::Delete(id));
            ui.close();
        }
    });
}

/// The eye of a saved channel lays it over the picture as a tint. The
/// picture's own channels are seen or not by which row is chosen.
fn eye(app: &PhotogonApp, ui: &mut Ui, rect: Rect, what: Shown, name: &str, ask: &mut Option<Ask>) {
    let Some(tab) = app.tab() else { return };
    let seen = match what {
        Shown::Saved(id) => {
            let channel = tab.main_doc().channel(id);
            is_on(app, what) || channel.is_some_and(|c| c.visible)
        }
        _ => is_on(app, Shown::Picture) || is_on(app, what),
    };
    let area = Rect::from_min_size(rect.min + vec2(2.0, 6.0), vec2(22.0, 22.0));
    let Shown::Saved(id) = what else {
        if seen {
            icons::paint(ui.painter(), area.shrink(3.0), Icon::Eye, theme::text_dim());
        }
        return;
    };
    let mut own = ui.new_child(egui::UiBuilder::new().max_rect(area));
    let (icon, tip) = if seen {
        (Icon::Eye, format!("Hide {name}"))
    } else {
        (Icon::EyeOff, format!("Show {name}"))
    };
    if icons::button(&mut own, icon, &tip, false, 22.0).clicked() {
        *ask = Some(Ask::Eye(id));
    }
}

fn answer(app: &mut PhotogonApp, ask: Ask) {
    match ask {
        Ask::Show(Shown::Saved(id)) => return app.enter_channel(id),
        Ask::Select(Shown::Saved(id), op) => {
            let Some(tab) = app.tab_mut() else { return };
            let whole = tab.whole();
            let plane = whole.channel(id).map(|c| c.plane.clone());
            if let Some(plane) = plane {
                tab.edit("Load Selection", |doc| doc.select_values(&plane, op));
            }
            return;
        }
        _ => {}
    }
    if !app.leave_channel() {
        return;
    }
    let Some(tab) = app.tab_mut() else { return };
    match ask {
        Ask::Show(Shown::Plate(plate)) => (tab.proof.plate, tab.channel) = (Some(plate), None),
        Ask::Show(_) => (tab.proof.plate, tab.channel) = (None, None),
        Ask::Select(Shown::Plate(plate), op) => app.select_plate(Some(plate), op),
        Ask::Select(_, op) => app.select_plate(None, op),
        Ask::Copy(source) => {
            let dialog = CopyChannel::new(tab, source);
            app.dialog = Some(Dialog::CopyChannel(dialog));
        }
        Ask::Delete(id) => {
            tab.edit("Delete Channel", |doc| doc.remove_channel(id));
            tab.channel = None;
        }
        Ask::Options(id) => {
            tab.channel = Some(id);
            app.dialog = crate::dialogs::ChannelDialog::options(&tab.doc, id).map(Dialog::Channel);
        }
        Ask::Eye(id) => tab.edit("Channel Visibility", |doc| {
            if let Some(c) = doc.channel_mut(id) {
                c.visible = !c.visible;
            }
        }),
    }
}

/// The buttons at the foot of the panel.
pub fn footer(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        to_the_right(ui, 6, SIDE);
        for (command, icon, tip) in [
            (
                Command::LoadSelection,
                Icon::RectSelect,
                "Load Channel as Selection",
            ),
            (
                Command::SaveSelection,
                Icon::Mask,
                "Save Selection as Channel",
            ),
            (Command::ChannelNew, Icon::Plus, "New Alpha Channel"),
            (
                Command::ChannelDuplicate,
                Icon::Duplicate,
                "Duplicate Channel",
            ),
            (Command::ChannelInvert, Icon::Invert, "Invert Channel"),
            (Command::ChannelDelete, Icon::Trash, "Delete Channel"),
        ] {
            ui.add_enabled_ui(command.enabled(app), |ui| {
                if icons::button(ui, icon, tip, false, SIDE).clicked() {
                    let ctx = ui.ctx().clone();
                    app.run(&ctx, command);
                }
            });
        }
    });
}
