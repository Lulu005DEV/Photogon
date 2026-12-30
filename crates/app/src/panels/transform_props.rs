//! Properties: where the picked layers are, how big, and turning them, by
//! number; and lining several up.

use egui::{DragValue, Id, Response, Ui};
use kurbo::Affine;
use photogon_core::doc::FramePart;
use photogon_core::mode::ColorMode;
use photogon_core::transform::{Quality, transform_bounds_whole, transform_layer};
use photogon_core::{IRect, LayerId, LayerKind};

use crate::app::PhotogonApp;
use crate::commands::Command as C;
use crate::icons::{self, Icon};

/// The boxes, as typed so far.
#[derive(Clone, Copy, PartialEq)]
struct Numbers {
    /// What the layers covered when the numbers were filled in.
    from: IRect,
    w: f32,
    h: f32,
    x: f32,
    y: f32,
    turn: f32,
}

impl Numbers {
    fn of(from: IRect) -> Self {
        Self {
            from,
            w: from.w as f32,
            h: from.h as f32,
            x: from.x as f32,
            y: from.y as f32,
            turn: 0.0,
        }
    }

    /// From where the layers are to what the boxes say. They turn about their
    /// middle.
    fn map(&self) -> Affine {
        let (x, y) = (f64::from(self.x), f64::from(self.y));
        let (w, h) = (f64::from(self.w), f64::from(self.h));
        let grow =
            Affine::scale_non_uniform(w / f64::from(self.from.w), h / f64::from(self.from.h));
        let home = Affine::translate((-f64::from(self.from.x), -f64::from(self.from.y)));
        let turn = Affine::rotate_about(
            f64::from(self.turn).to_radians(),
            (x + w / 2.0, y + h / 2.0),
        );
        turn * Affine::translate((x, y)) * grow * home
    }
}

fn movable(app: &PhotogonApp) -> Vec<LayerId> {
    let Some(tab) = app.tab() else {
        return Vec::new();
    };
    let doc = &tab.doc;
    let able = |id: &LayerId| {
        doc.layer(*id).is_some_and(|l| {
            let fixed = matches!(l.props.kind, LayerKind::Adjustment(_) | LayerKind::Fill(_));
            !fixed && !l.locks().position
        })
    };
    let mut ids = tab.linked_targets();
    ids.retain(able);
    ids
}

fn number(ui: &mut Ui, name: &str, value: &mut f32, unit: &str) -> Response {
    let label = ui.label(name);
    let drag = DragValue::new(value)
        .speed(0.5)
        .max_decimals(1)
        .suffix(unit)
        .update_while_editing(false);
    ui.add_sized([72.0, 20.0], drag).labelled_by(label.id)
}

/// The same direction from -180 to 180 degrees.
fn around(degrees: f32) -> f32 {
    let d = (degrees + 180.0).rem_euclid(360.0) - 180.0;
    if d <= -180.0 { 180.0 } else { d }
}

/// How far a text or a smart object is turned already. Other layers do not
/// remember it.
fn kept_angle(app: &PhotogonApp, ids: &[LayerId]) -> f32 {
    let [one] = ids else {
        return 0.0;
    };
    let layer = app.tab().and_then(|t| t.doc.layer(*one));
    let map = match layer.map(|l| &l.props.kind) {
        Some(LayerKind::Text(t)) => t.transform,
        Some(LayerKind::Smart(s)) => s.transform,
        _ => return 0.0,
    };
    (map[1].atan2(map[0]).to_degrees() * 100.0).round() as f32 / 100.0
}

/// Whether a box was let go or left this frame.
fn done(r: &Response) -> bool {
    r.drag_stopped() || r.lost_focus()
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let ids = movable(app);
    let area = app.tab().and_then(|t| {
        let bounds = ids
            .iter()
            .filter_map(|&id| transform_bounds_whole(&t.doc, id));
        match t.part_to_change(&ids) {
            Some((id, part)) => t.doc.part_box(id, part),
            None => bounds.reduce(|a, b| a.union(b)),
        }
    });
    // A single shape has its own numbers, which keep it live.
    let live = matches!(ids.as_slice(), [one] if app
        .tab()
        .and_then(|t| t.doc.layer(*one))
        .is_some_and(|l| matches!(l.props.kind, LayerKind::Shape(_))));
    // So has an artboard, whose size is not that of what is on it.
    let board = matches!(ids.as_slice(), [one] if app
        .tab()
        .is_some_and(|t| t.doc.artboard(*one).is_some()));
    // The channels of a Multichannel picture are as large as the picture.
    let sheets = app
        .tab()
        .is_some_and(|t| t.doc.info.mode == ColorMode::Multichannel);
    if let Some(area) = area.filter(|_| !live && !board && !sheets) {
        transform(app, ui, &ids, area);
    }
    if app.tab().is_some_and(|t| t.targets().len() > 1) {
        align(app, ui);
    }
}

fn transform(app: &mut PhotogonApp, ui: &mut Ui, ids: &[LayerId], area: IRect) {
    let key = Id::NULL.with("properties-transform");
    let held: Option<Numbers> = ui.data(|d| d.get_temp(key));
    let kept = kept_angle(app, ids);
    let mut n = held
        .filter(|n| n.from == area)
        .unwrap_or_else(|| Numbers::of(area));
    let link_key = key.with("link");
    let mut link: bool = ui.data(|d| d.get_temp(link_key)).unwrap_or(true);
    let ratio = area.h as f32 / area.w as f32;
    ui.separator();
    ui.weak("Transform");
    let mut finished = false;
    egui::Grid::new("transform-numbers")
        .num_columns(5)
        .min_col_width(8.0)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            let w = number(ui, "W", &mut n.w, " px");
            if w.changed() {
                n.w = n.w.max(1.0);
                if link {
                    n.h = (n.w * ratio).max(1.0);
                }
            }
            let tip = "Keep the shape of the layer";
            if icons::button(ui, Icon::Link, tip, link, 20.0).clicked() {
                link = !link;
            }
            let x = number(ui, "X", &mut n.x, " px");
            ui.end_row();
            let h = number(ui, "H", &mut n.h, " px");
            if h.changed() {
                n.h = n.h.max(1.0);
                if link {
                    n.w = (n.h / ratio).max(1.0);
                }
            }
            ui.label("");
            let y = number(ui, "Y", &mut n.y, " px");
            ui.end_row();
            let mut angle = around(kept + n.turn);
            let turn = number(ui, "Angle", &mut angle, "°");
            if turn.changed() {
                n.turn = around(angle - kept);
            }
            finished = [w, h, x, y, turn].iter().any(done);
        });
    ui.data_mut(|d| d.insert_temp(link_key, link));
    if !finished || n == Numbers::of(area) {
        ui.data_mut(|d| d.insert_temp(key, n));
        return;
    }
    ui.data_mut(|d| d.remove::<Numbers>(key));
    let fonts = app.fonts.clone();
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let only_moved = (n.w, n.h, n.turn) == (area.w as f32, area.h as f32, 0.0);
    let part = tab.part_to_change(ids);
    tab.edit("Free Transform", |doc| {
        if let Some((id, part)) = part.filter(|p| p.1 != FramePart::Both) {
            doc.map_frame_part(id, part, n.map());
            return;
        }
        for &id in ids {
            if only_moved {
                let by = (n.x.round() as i32 - area.x, n.y.round() as i32 - area.y);
                doc.translate_layer(id, by.0, by.1);
            } else {
                transform_layer(doc, id, n.map(), Quality::Automatic, &mut fonts.library());
            }
        }
    });
}

fn align(app: &mut PhotogonApp, ui: &mut Ui) {
    ui.separator();
    ui.weak("Align and Distribute");
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for (command, icon) in [
            (C::AlignLeft, Icon::AlignLeft),
            (C::AlignHCenter, Icon::AlignMiddle),
            (C::AlignRight, Icon::AlignRight),
            (C::AlignTop, Icon::AlignTop),
            (C::AlignVCenter, Icon::AlignCenter),
            (C::AlignBottom, Icon::AlignBottom),
            (C::DistributeHSpacing, Icon::SpaceAcross),
            (C::DistributeVSpacing, Icon::SpaceDown),
        ] {
            ui.add_enabled_ui(command.enabled(app), |ui| {
                if icons::button(ui, icon, command.label(), false, 26.0).clicked() {
                    app.run(&ctx, command);
                }
            });
        }
    });
}
