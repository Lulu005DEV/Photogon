//! The Histogram panel: how many pixels sit at each level, counted on a
//! background thread so a big picture never stalls the window.

use egui::{Color32, ComboBox, Pos2, Sense, Stroke, Ui, pos2, vec2};
use photogon_core::adjust::{Histogram, histogram_stats, percentile};
use photogon_core::mode::ColorMode;

use super::histogram_state::{Channel, Counted, Source};
use crate::app::PhotogonApp;
use crate::theme;

/// Pictures with more pixels than this are sampled by the core counter.
const SAMPLED_ABOVE: u64 = 2_000_000;
const HEIGHT: f32 = 110.0;

fn pick<T: Copy + PartialEq>(ui: &mut Ui, name: &str, value: &mut T, all: &[(T, &str)]) {
    let shown = all.iter().find(|(v, _)| v == value).map_or("", |(_, l)| *l);
    ComboBox::from_id_salt(name)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (v, l) in all {
                ui.selectable_value(value, *v, *l);
            }
        })
        .response
        .on_hover_text(name);
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let Some(tab) = app.tabs.get(app.current) else {
        ui.weak("No document");
        return;
    };
    let compact = app.settings.panels.histogram_compact;
    let state = &mut app.workspace.histogram;
    state.poll();
    ui.horizontal(|ui| {
        let mode = &tab.doc.info.mode;
        state.channel = state.channel.fitting(mode);
        pick(ui, "Channel", &mut state.channel, &Channel::list(mode));
        pick(
            ui,
            "Source",
            &mut state.source,
            &[
                (Source::Entire, "Entire Image"),
                (Source::Layer, "Selected Layer"),
            ],
        );
        if ui.button("Refresh").clicked() {
            state.refresh();
        }
    });
    let what = match tab.doc.active {
        Some(id) if state.source == Source::Layer => Counted::Layer(id),
        _ => Counted::Picture,
    };
    let key = (tab.id, tab.history.state(), tab.history.applied(), what);
    let channel = state.channel;
    let Some(counts) = state.counts(&ctx, &tab.doc, key) else {
        ui.horizontal(|ui| {
            crate::widgets::busy(ui);
            ui.weak("Counting");
        });
        return;
    };
    let level = plot(ui, counts, channel, &tab.doc.info.mode);
    if compact {
        return;
    }
    let index = match channel {
        Channel::All | Channel::Luminosity => 0,
        Channel::One(i) => i.min(4),
    };
    readout(ui, &counts[index], level);
    if u64::from(tab.doc.width) * u64::from(tab.doc.height) > SAMPLED_ABOVE {
        ui.weak("Large pictures are counted from a sample of their pixels.");
    }
}

/// What a channel's bars are drawn in.
fn channel_color(mode: &ColorMode, i: usize) -> Color32 {
    let inks = [
        [40, 180, 220],
        [220, 60, 160],
        [225, 200, 50],
        [150, 150, 150],
    ];
    let light = [[230, 60, 60], [60, 200, 80], [70, 110, 240]];
    let lab = [[190, 190, 190], [210, 90, 130], [200, 180, 60]];
    let i = i.saturating_sub(1);
    let [r, g, b] = match mode {
        ColorMode::Cmyk => inks[i.min(3)],
        ColorMode::Lab => lab[i.min(2)],
        _ => light[i.min(2)],
    };
    Color32::from_rgb(r, g, b)
}

/// Draws the bars and returns the level under the pointer, if any.
fn plot(ui: &mut Ui, counts: &Histogram, channel: Channel, mode: &ColorMode) -> Option<u8> {
    let width = ui.available_width().max(64.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Histogram graph"));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, theme::surround());
    let count = mode.channel_names().len();
    let layers: Vec<_> = match channel {
        Channel::All => (1..count)
            .map(|i| (i, channel_color(mode, i).gamma_multiply(0.47)))
            .collect(),
        Channel::One(i) => vec![(i.min(4), channel_color(mode, i))],
        Channel::Luminosity => vec![(0, Color32::from_gray(190))],
    };
    // Square roots keep small counts visible beside a tall spike.
    let top = layers
        .iter()
        .flat_map(|(i, _)| counts[*i].iter().copied())
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let top = top.sqrt();
    for (i, colour) in &layers {
        for (level, &n) in counts[*i].iter().enumerate() {
            let x = rect.left() + (level as f32 + 0.5) / 256.0 * rect.width();
            let h = (n as f32).sqrt() / top * (rect.height() - 4.0);
            painter.line_segment(
                [pos2(x, rect.bottom()), pos2(x, rect.bottom() - h)],
                Stroke::new((rect.width() / 256.0).max(1.0), *colour),
            );
        }
    }
    let at = response.hover_pos()?;
    let level = ((at.x - rect.left()) / rect.width() * 256.0).clamp(0.0, 255.0) as u8;
    let x = rect.left() + (f32::from(level) + 0.5) / 256.0 * rect.width();
    painter.line_segment(
        [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
        Stroke::new(1.0, theme::accent()),
    );
    Some(level)
}

fn readout(ui: &mut Ui, counts: &[u32; 256], level: Option<u8>) {
    let s = histogram_stats(counts);
    egui::Grid::new("histogram-stats")
        .num_columns(4)
        .spacing([10.0, 2.0])
        .show(ui, |ui| {
            ui.weak("Mean");
            ui.label(format!("{:.2}", s.mean));
            ui.weak("Level");
            ui.label(level.map_or("-".into(), |l| l.to_string()));
            ui.end_row();
            ui.weak("Std Dev");
            ui.label(format!("{:.2}", s.std_dev));
            ui.weak("Count");
            ui.label(level.map_or("-".into(), |l| counts[usize::from(l)].to_string()));
            ui.end_row();
            ui.weak("Median");
            ui.label(s.median.to_string());
            ui.weak("Percentile");
            ui.label(level.map_or("-".into(), |l| {
                format!("{:.2}%", percentile(counts, l) * 100.0)
            }));
            ui.end_row();
            ui.weak("Pixels");
            ui.label(s.pixels.to_string());
            ui.end_row();
        });
}
