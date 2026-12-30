//! The Curve panel: four sliders, or points for all colors and for each.

use egui::{Color32, Pos2, Sense, Shape, Stroke, Ui, pos2, vec2};
use photogon_core::develop::{Curve, regions};

use super::rows::row;
use super::session::{Pick, Session};
use crate::icons::{self, Icon};
use crate::panels::curve as graph;
use crate::theme;

const TABS: [&str; 5] = ["Sliders", "All", "Red", "Green", "Blue"];

pub(super) fn show(s: &mut Session, ui: &mut Ui) {
    let counts = s.scopes.levels;
    ui.horizontal(|ui| {
        for (i, name) in TABS.into_iter().enumerate() {
            if ui.selectable_label(s.side.curve == i, name).clicked() {
                s.side.curve = i;
                s.side.graph.point = None;
            }
        }
        if s.side.curve == 0 {
            let on = s.pick == Some(Pick::Curve);
            let tip = "Drag up and down on the picture to change the tones there";
            if icons::button(ui, Icon::Adjust, tip, on, 22.0).clicked() {
                s.pick = (!on).then_some(Pick::Curve);
            }
        }
    });
    let counts = counts.map(|l| super::canvas::counts(&l, s.side.curve.saturating_sub(1)));
    if s.side.curve == 0 {
        sliders(&mut s.now().curve, counts.as_ref(), ui);
        return;
    }
    let channel = s.side.curve - 1;
    let at = s.at.min(s.photos.len() - 1);
    let points = &mut s.photos[at].now.curve.points[channel];
    // A straight curve is kept as no points at all.
    let mut shown = if points.len() < 2 {
        vec![(0, 0), (255, 255)]
    } else {
        points.clone()
    };
    s.side.graph.channel = channel;
    s.side.graph.under = s.under;
    graph::editor(ui, &mut shown, counts.as_ref(), &[], &mut s.side.graph);
    if shown[..] == [(0, 0), (255, 255)] {
        shown.clear();
    }
    *points = shown;
    let bent = !points.is_empty();
    ui.horizontal(|ui| {
        if let Some((x, y)) = s.side.graph.point.and_then(|i| points.get(i)) {
            ui.weak(format!("Input {x}   Output {y}"));
        }
        if ui.add_enabled(bent, egui::Button::new("Reset")).clicked() {
            points.clear();
            s.side.graph.point = None;
        }
    });
}

fn sliders(c: &mut Curve, counts: Option<&[u32; 256]>, ui: &mut Ui) {
    let side = ui.available_width().clamp(120.0, 256.0);
    let (area, response) = ui.allocate_exact_size(vec2(side, side * 0.75), Sense::drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Curve regions"));
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 2.0, theme::surround());
    if let Some(counts) = counts {
        graph::bars(ui, area, counts, None);
    }
    let at = |x: f32, y: f32| -> Pos2 {
        pos2(
            area.min.x + x * area.width(),
            area.max.y - y * area.height(),
        )
    };
    let grid = Stroke::new(1.0, theme::border());
    for v in c.splits {
        painter.vline(at(v / 100.0, 0.0).x, area.y_range(), grid);
    }
    let line = |f: &dyn Fn(f32) -> f32| {
        let list = (0..=80).map(|i| i as f32 / 80.0);
        list.map(|x| at(x, f(x))).collect::<Vec<_>>()
    };
    painter.add(Shape::line(line(&|x| x), grid));
    let shown = line(&|x| regions(c, x));
    painter.add(Shape::line(shown, Stroke::new(1.6, Color32::WHITE)));
    // The borders between the regions are moved below the graph.
    if let Some(p) = response.interact_pointer_pos() {
        let x = ((p.x - area.min.x) / area.width() * 100.0).clamp(0.0, 100.0);
        let near = |i: &usize| ((c.splits[*i] - x).abs() * 10.0) as i32;
        let i = ui.data_mut(|d| {
            let id = response.id.with("split");
            let kept = d.get_temp::<usize>(id).filter(|_| !response.drag_started());
            let i = kept.unwrap_or_else(|| (0..3).min_by_key(near).unwrap_or(0));
            d.insert_temp(id, i);
            i
        });
        let low = if i == 0 { 10.0 } else { c.splits[i - 1] + 10.0 };
        let high = if i == 2 { 90.0 } else { c.splits[i + 1] - 10.0 };
        c.splits[i] = x.clamp(low, high.max(low)).round();
    }
    let names = ["Highlights", "Lights", "Darks", "Shadows"];
    for (v, n) in c.regions.iter_mut().zip(names) {
        row(ui, n, v, (-100.0, 100.0), 0.0, None);
    }
}
