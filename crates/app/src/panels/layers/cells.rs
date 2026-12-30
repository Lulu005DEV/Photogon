//! The thumbnails in a row: the layer, its mask and its vector mask.

use egui::{Align2, FontId, Image, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2};
use photogon_core::doc::{FramePart, LinkState, Row};

use super::info::{Face, Info};
use super::{clicks, drag};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};
use crate::theme;

/// What a cell is for, for its name and tooltip.
pub(super) struct About<'a> {
    pub label: String,
    pub hint: &'a str,
    /// Painting goes here: it gets the frame.
    pub target: bool,
}

pub(super) fn cell(ui: &mut Ui, room: (f32, f32), face: &Face, about: &About) -> Response {
    let size = match face {
        Face::Picture(t) => t.resolution_vec2() / 2.0,
        _ => vec2(room.0.clamp(20.0, 34.0), room.1.clamp(18.0, 26.0)),
    };
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let (label, target) = (&about.label, about.target);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, target, label));
    paint(ui, rect, face);
    if target {
        let line = Stroke::new(1.5, theme::accent());
        ui.painter()
            .rect_stroke(rect, 1.0, line, StrokeKind::Outside);
    }
    response.on_hover_text(format!("{label}{}", crate::settings::keys(about.hint)))
}

fn paint(ui: &Ui, rect: Rect, face: &Face) {
    let painter = ui.painter();
    match face {
        Face::Picture(texture) => {
            Image::new((texture.id(), rect.size())).paint_at(ui, rect);
        }
        Face::Letter => {
            painter.rect_filled(rect, 2.0, theme::hover());
            let font = FontId::proportional((rect.height() * 0.8).min(20.0));
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "T",
                font,
                theme::text(),
            );
        }
        Face::Kind(prims) => {
            painter.rect_filled(rect, 2.0, theme::hover());
            let icon = Rect::from_center_size(rect.center(), vec2(18.0, 18.0));
            icons::paint_prims(painter, icon, prims, theme::text());
        }
        Face::Folder => {
            let icon = Rect::from_center_size(rect.center(), vec2(20.0, 20.0));
            icons::paint(painter, icon, Icon::Folder, theme::text_dim());
        }
    }
}

/// A small mark in the corner that says a layer is a smart object or a shape.
fn badge(ui: &Ui, rect: Rect, icon: Icon) {
    let at = Rect::from_min_size(rect.max - vec2(12.0, 12.0), vec2(12.0, 12.0));
    ui.painter().rect_filled(at, 2.0, theme::panel());
    icons::paint(ui.painter(), at.shrink(1.0), icon, theme::text());
}

/// Says that the file of a linked smart object has changed or is gone.
fn link_mark(ui: &Ui, rect: Rect, state: Option<LinkState>) {
    let (color, sign, tip) = match state {
        Some(LinkState::Changed) => (
            egui::Color32::from_rgb(0xe8, 0xb0, 0x30),
            "!",
            "The linked file has changed.\n\
             Layer > Smart Objects > Update Modified Content reads it again.",
        ),
        Some(LinkState::Missing) => (
            egui::Color32::from_rgb(0xe0, 0x40, 0x40),
            "?",
            "The linked file is missing.\nLayer > Smart Objects > Relink to File finds it.",
        ),
        _ => return,
    };
    let at = Rect::from_min_size(rect.left_top() - vec2(1.0, 1.0), vec2(12.0, 12.0));
    ui.painter().circle_filled(at.center(), 6.0, color);
    let font = FontId::proportional(10.0);
    let dark = egui::Color32::BLACK;
    ui.painter()
        .text(at.center(), Align2::CENTER_CENTER, sign, font, dark);
    let id = ui.scope_id().with("link-mark");
    let mark = ui.interact(at, id, Sense::hover()).on_hover_text(tip);
    mark.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, tip));
}

/// The chain between a layer and its mask.
fn chain(app: &mut PhotogonApp, ui: &mut Ui, row: Row, info: &Info) {
    let (rect, response) = ui.allocate_exact_size(vec2(9.0, 18.0), Sense::click());
    let tip = format!("Link the mask of {}", info.name);
    let on = info.mask_linked;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &tip));
    if on {
        icons::paint(ui.painter(), rect, Icon::Link, theme::text_dim());
    } else if response.hovered() {
        ui.painter()
            .circle_filled(rect.center(), 1.5, theme::text_dim());
    }
    if response.clicked()
        && let Some(tab) = app.tab_mut()
    {
        tab.edit("Link Mask", |doc| {
            if let Some(l) = doc.layer_mut(row.id) {
                l.props.mask_unlinked = on;
            }
        });
    }
}

/// The outline of a frame, before the picture in it.
fn frame_cell(
    app: &mut PhotogonApp,
    ui: &mut Ui,
    row: Row,
    rows: &[Row],
    info: &Info,
    selected: bool,
) -> Response {
    let room = app.settings.panels.thumbs.points();
    let part = app.tab().map_or(FramePart::Both, |t| t.frame_part(row.id));
    let about = About {
        label: format!("Frame of {}", info.name),
        hint: "\nClick it to move or resize the frame alone, the picture beside it\n\
               for the picture alone, and Shift-click for both",
        target: selected && part != FramePart::Content,
    };
    let response = cell(ui, room, &Face::Kind(Icon::Frame.prims()), &about);
    clicks::plain(app, ui, &response, row, rows);
    clicks::part(app, ui, &response, row.id, FramePart::Frame);
    let picked = app.tab().map(|t| t.targets()).unwrap_or_default();
    drag::start(app, &response, row.id, &picked);
    response
}

/// Draws the cells and acts on clicks. Gives back their joined response, for
/// the right-click menu.
pub(super) fn show(
    app: &mut PhotogonApp,
    ui: &mut Ui,
    row: Row,
    rows: &[Row],
    info: &Info,
    selected: bool,
) -> Option<Response> {
    let room = app.settings.panels.thumbs.points();
    let tab = app.tab()?;
    let on_mask = tab.mask_target() == Some(row.id);
    let on_vector = tab.vector_target() == Some(row.id);
    let picked = tab.targets();
    let part = tab.frame_part(row.id);
    let mut all: Option<Response> = None;
    if info.frame.is_some() {
        all = Some(frame_cell(app, ui, row, rows, info, selected));
    }
    let shown = info.face.as_ref().filter(|_| info.frame != Some(true));
    if let Some(face) = shown {
        let masked = info.mask.is_some() || info.vector.is_some();
        let about = About {
            label: match face {
                _ if info.frame.is_some() => format!("Contents of {}", info.name),
                Face::Picture(_) => format!("Edit pixels of {}", info.name),
                _ => format!("Thumbnail of {}", info.name),
            },
            hint: match face {
                Face::Picture(_) => "\nCtrl-click loads it as a selection",
                Face::Letter => "\nDouble-click selects its text",
                _ => "",
            },
            target: if info.frame.is_some() {
                selected && !on_mask && part != FramePart::Frame
            } else {
                selected && masked && !on_mask && !on_vector
            },
        };
        let response = cell(ui, room, face, &about);
        if info.smart {
            let icon = if info.link_state.is_some() {
                Icon::Link
            } else {
                Icon::Smart
            };
            badge(ui, response.rect, icon);
            link_mark(ui, response.rect, info.link_state);
        } else if info.shape {
            badge(ui, response.rect, Icon::Shape);
        }
        clicks::thumbnail(app, ui, &response, row, rows, info);
        drag::start(app, &response, row.id, &picked);
        if info.frame.is_some() {
            clicks::part(app, ui, &response, row.id, FramePart::Content);
        }
        all = Some(all.map_or(response.clone(), |a| a | response));
    }
    if let Some(texture) = &info.mask {
        chain(app, ui, row, info);
        let about = About {
            label: format!("Edit mask of {}", info.name),
            hint: "\nShift-click turns it off, Alt-click shows it, Ctrl-click loads it\n\
                   Drag onto a layer to move it (Alt copies)",
            target: on_mask,
        };
        let response = cell(ui, room, &Face::Picture(texture.clone()), &about);
        if info.mask_off {
            cross(ui, response.rect);
        }
        clicks::mask(app, ui, &response, row);
        drag::mask(&response, row.id);
        all = Some(all.map_or(response.clone(), |a| a | response));
    }
    if let Some((texture, off)) = &info.vector {
        let about = About {
            label: format!("Edit vector mask of {}", info.name),
            hint: "\nShift-click turns it off, Ctrl-click loads it\n\
                   The Pen and the path tools change it while it is chosen",
            target: on_vector,
        };
        let response = cell(ui, room, &Face::Picture(texture.clone()), &about);
        if *off {
            cross(ui, response.rect);
        }
        clicks::vector(app, ui, &response, row);
        all = Some(all.map_or(response.clone(), |a| a | response));
    }
    all
}

/// The red cross over a mask that is switched off.
pub(super) fn cross(ui: &Ui, rect: Rect) {
    let line = Stroke::new(2.0, egui::Color32::from_rgb(0xe0, 0x30, 0x30));
    let r = rect.shrink(2.0);
    ui.painter()
        .line_segment([r.left_top(), r.right_bottom()], line);
    ui.painter()
        .line_segment([r.right_top(), r.left_bottom()], line);
}
