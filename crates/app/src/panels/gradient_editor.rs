//! Editing a color ramp: a bar with opacity stops on its upper edge and color
//! stops on its lower edge. Click beside the bar to add a stop, drag one to move it or off the
//! strip to remove it, and change the chosen one in the rows below.

use egui::{Color32, DragValue, Rect, Sense, Ui, WidgetInfo, pos2, vec2};
use photogon_core::fill::{ColorRamp, Method};

use super::gradient_noise;
use super::gradient_stops::{Act, Mark, ON_BAR, STRIP, Side, strip};
use super::gradient_swatch::paint;
use crate::color_picker::rgb_box;
use crate::widgets::{ComboBox, Slider};

const BAR: f32 = 34.0;

/// Shows the editor. Returns true if the ramp changed.
pub fn show(ui: &mut Ui, ramp: &mut ColorRamp, selected: &mut usize) -> bool {
    editor(ui, ramp, selected, true)
}

/// The editor for ramps whose opacity is not used.
pub fn show_opaque(ui: &mut Ui, ramp: &mut ColorRamp, selected: &mut usize) -> bool {
    editor(ui, ramp, selected, false)
}

fn editor(ui: &mut Ui, ramp: &mut ColorRamp, selected: &mut usize, opacity: bool) -> bool {
    let before = ramp.clone();
    gradient_noise::kind(ui, ramp);
    if ramp.noise.is_some() {
        let size = vec2(ui.available_width().clamp(120.0, 320.0), BAR);
        let (bar, _) = ui.allocate_exact_size(size, Sense::hover());
        paint(ui.painter(), bar, ramp);
        gradient_noise::rows(ui, ramp);
        return *ramp != before;
    }
    *selected = (*selected).min(ramp.stops.len().saturating_sub(1));
    // Which opacity stop is chosen, if one is and not a color.
    let key = ui.scope_id().with("chosen-opacity-stop");
    let mut clear = ui.data(|d| d.get_temp::<Option<usize>>(key)).flatten();
    let width = ui.available_width().clamp(120.0, 320.0);
    let out = STRIP - ON_BAR;
    let above = if opacity { out } else { 0.0 };
    let (all, _) = ui.allocate_exact_size(vec2(width, above + BAR + out), Sense::hover());
    // Room for half a mark at each end.
    let bar = Rect::from_min_size(
        pos2(all.left() + 8.0, all.top() + above),
        vec2(width - 16.0, BAR),
    );
    let response = ui.interact(bar, ui.scope_id().with("gradient-bar"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, "Gradient bar"));
    paint(ui.painter(), bar, ramp);
    let clicked = response.interact_pointer_pos();
    if let Some(at) = clicked.filter(|_| response.clicked()) {
        *selected = ramp.insert((at.x - bar.left()) / bar.width());
        clear = None;
    }
    if opacity {
        let area = Rect::from_min_max(all.min, pos2(all.right(), bar.top() + ON_BAR));
        opacities(ui, ramp, (bar, area), &mut clear);
    }
    let area = Rect::from_min_max(pos2(all.left(), bar.bottom() - ON_BAR), all.max);
    colors(ui, ramp, (bar, area), selected, &mut clear);
    ui.data_mut(|d| d.insert_temp(key, clear));
    match clear {
        Some(i) => opacity_row(ui, ramp, i, &mut clear),
        None => color_row(ui, ramp, selected),
    }
    ui.data_mut(|d| d.insert_temp(key, clear));
    whole(ui, ramp, selected);
    *ramp != before
}

fn opacities(
    ui: &mut Ui,
    ramp: &mut ColorRamp,
    (bar, area): (Rect, Rect),
    chosen: &mut Option<usize>,
) {
    let side = Side {
        below: false,
        name: "Opacity stop",
    };
    let stops = ramp.opacity_stops();
    let marks: Vec<Mark> = stops
        .iter()
        .map(|c| Mark {
            pos: c.pos,
            // Black is solid and white is clear.
            color: Color32::from_gray(255 - (c.opacity * 255.0) as u8),
            mid: c.mid,
        })
        .collect();
    match strip(ui, bar, area, side, &marks, *chosen) {
        Some(Act::Choose(i)) => *chosen = Some(i),
        Some(Act::Move(i, to)) => ramp.move_clear(i, to),
        Some(Act::Middle(i, to)) => ramp.edit_clear(i, |c| c.mid = to),
        Some(Act::Remove(i)) => {
            if ramp.remove_clear(i) {
                *chosen = Some(i.saturating_sub(1));
            }
        }
        Some(Act::Add(at)) => *chosen = Some(ramp.insert_clear(at)),
        None => {}
    }
}

fn colors(
    ui: &mut Ui,
    ramp: &mut ColorRamp,
    (bar, area): (Rect, Rect),
    selected: &mut usize,
    clear: &mut Option<usize>,
) {
    let side = Side {
        below: true,
        name: "Gradient stop",
    };
    let marks: Vec<Mark> = ramp
        .stops
        .iter()
        .map(|s| Mark {
            pos: s.pos,
            color: Color32::from_rgb(s.color[0], s.color[1], s.color[2]),
            mid: s.mid,
        })
        .collect();
    let chosen = clear.is_none().then_some(*selected);
    let act = strip(ui, bar, area, side, &marks, chosen);
    match act {
        Some(Act::Choose(i)) => *selected = i,
        Some(Act::Move(i, to)) => ramp.move_stop(i, to),
        Some(Act::Middle(i, to)) => {
            if let Some(s) = ramp.stops.get_mut(i) {
                s.mid = to;
            }
        }
        Some(Act::Remove(i)) => {
            if ramp.remove(i) {
                *selected = i.saturating_sub(1);
            }
        }
        Some(Act::Add(at)) => *selected = ramp.insert(at),
        None => {}
    }
    if act.is_some() {
        *clear = None;
    }
}

/// The place of a stop, in percent. True when it was changed.
fn location(ui: &mut Ui, name: &str, pos: &mut f32) -> bool {
    let text = ui.label("Location");
    let mut percent = *pos * 100.0;
    let edit = DragValue::new(&mut percent)
        .range(0.0..=100.0)
        .suffix("%")
        .max_decimals(1)
        .speed(0.5);
    let changed = ui
        .add(edit)
        .labelled_by(text.id)
        .on_hover_text(name)
        .changed();
    if changed {
        *pos = percent / 100.0;
    }
    changed
}

fn opacity_row(ui: &mut Ui, ramp: &mut ColorRamp, i: usize, chosen: &mut Option<usize>) {
    let stops = ramp.opacity_stops();
    let Some(mut stop) = stops.get(i).copied() else {
        *chosen = None;
        return;
    };
    ui.horizontal(|ui| {
        if location(ui, "Where the opacity stop is", &mut stop.pos) {
            ramp.move_clear(i, stop.pos);
        }
        let many = stops.len() > 2;
        if ui
            .add_enabled(many, egui::Button::new("Delete stop"))
            .clicked()
            && ramp.remove_clear(i)
        {
            *chosen = Some(i.saturating_sub(1));
        }
    });
    let mut percent = (stop.opacity * 100.0).round();
    let slider = Slider::new(&mut percent, 0.0..=100.0)
        .suffix("%")
        .max_decimals(0)
        .text("Opacity");
    if ui.add(slider).changed() {
        ramp.edit_clear(i, |c| c.opacity = percent / 100.0);
    }
}

fn color_row(ui: &mut Ui, ramp: &mut ColorRamp, selected: &mut usize) {
    let i = *selected;
    let Some(stop) = ramp.stops.get(i).copied() else {
        return;
    };
    ui.horizontal(|ui| {
        ui.label("Color");
        let mut rgb = [stop.color[0], stop.color[1], stop.color[2]];
        if rgb_box(ui, "Stop color", &mut rgb).changed() {
            ramp.stops[i].color[..3].copy_from_slice(&rgb);
        }
        let mut pos = stop.pos;
        if location(ui, "Where the color stop is", &mut pos) {
            ramp.move_stop(i, pos);
        }
        let many = ramp.stops.len() > 2;
        if ui
            .add_enabled(many, egui::Button::new("Delete stop"))
            .clicked()
            && ramp.remove(i)
        {
            *selected = i.saturating_sub(1);
        }
    });
}

/// What belongs to the ramp as a whole.
fn whole(ui: &mut Ui, ramp: &mut ColorRamp, selected: &mut usize) {
    ComboBox::from_label("Method")
        .selected_text(ramp.method.label())
        .show_ui(ui, |ui| {
            for (method, name) in Method::ALL {
                ui.selectable_value(&mut ramp.method, method, name);
            }
        });
    let mut smooth = ramp.smooth.round();
    let slider = Slider::new(&mut smooth, 0.0..=100.0)
        .suffix("%")
        .max_decimals(0)
        .text("Smoothness");
    if ui.add(slider).changed() {
        ramp.smooth = smooth;
    }
    if ui.button("Reverse colors").clicked() {
        ramp.reverse();
        *selected = ramp.stops.len() - 1 - (*selected).min(ramp.stops.len() - 1);
    }
}
