//! View > New Guide Layout: columns, rows and margins in one go.

use egui::{Context, DragValue, Ui};
use photogon_core::doc::Guide;

use super::{Outcome, frame};
use crate::app::PhotogonApp;

/// Columns or rows: how many, how wide each is (as wide as fits when none)
/// and the gutter between them, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bands {
    pub on: bool,
    pub count: u32,
    pub size: Option<f32>,
    pub gutter: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuideLayout {
    pub columns: Bands,
    pub rows: Bands,
    pub margin: bool,
    /// Top, left, bottom, right.
    pub margins: [f32; 4],
    pub center: bool,
    pub clear: bool,
}

impl Default for GuideLayout {
    fn default() -> Self {
        let bands = Bands {
            on: true,
            count: 8,
            size: None,
            gutter: 20.0,
        };
        Self {
            columns: bands,
            rows: Bands {
                on: false,
                count: 4,
                ..bands
            },
            margin: false,
            margins: [20.0; 4],
            center: false,
            clear: false,
        }
    }
}

impl Bands {
    /// Where the lines go between `from` and `to`.
    fn lines(&self, from: f32, to: f32, center: bool) -> Vec<f32> {
        if !self.on || self.count == 0 || to <= from {
            return Vec::new();
        }
        let n = self.count as f32;
        let gaps = self.gutter * (n - 1.0);
        let fits = ((to - from - gaps) / n).max(1.0);
        let size = self.size.unwrap_or(fits);
        let spare = (to - from) - (size * n + gaps);
        let start = if center && self.size.is_some() {
            from + (spare / 2.0).max(0.0)
        } else {
            from
        };
        let mut out = Vec::new();
        for i in 0..self.count {
            let at = start + i as f32 * (size + self.gutter);
            for line in [at, at + size] {
                if line <= to + 0.01 && out.last() != Some(&line.round()) {
                    out.push(line.round());
                }
            }
        }
        out
    }
}

impl GuideLayout {
    /// The guides for a picture of this size.
    pub fn guides(&self, w: f32, h: f32) -> Vec<Guide> {
        let [top, left, bottom, right] = if self.margin { self.margins } else { [0.0; 4] };
        let (x, y) = ((left, w - right), (top, h - bottom));
        let mut out = Vec::new();
        if self.margin {
            out.extend([Guide::vertical(x.0), Guide::vertical(x.1)]);
            out.extend([Guide::horizontal(y.0), Guide::horizontal(y.1)]);
        }
        let columns = self.columns.lines(x.0, x.1, self.center);
        out.extend(columns.into_iter().map(Guide::vertical));
        out.extend(
            (self.rows.lines(y.0, y.1, false))
                .into_iter()
                .map(Guide::horizontal),
        );
        out
    }
}

fn pixels(ui: &mut Ui, name: &str, value: &mut f32) {
    let label = ui.label(name);
    let drag = DragValue::new(value)
        .range(0.0..=30_000.0)
        .suffix(" px")
        .max_decimals(1);
    ui.add(drag).labelled_by(label.id);
}

fn bands(ui: &mut Ui, name: &str, size: &str, b: &mut Bands) {
    ui.checkbox(&mut b.on, name);
    ui.add_enabled_ui(b.on, |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Number");
            ui.add(DragValue::new(&mut b.count).range(1..=100))
                .labelled_by(label.id);
            let mut fixed = b.size.is_some();
            if ui.checkbox(&mut fixed, size).changed() {
                b.size = fixed.then_some(100.0);
            }
            if let Some(size) = &mut b.size {
                let drag = DragValue::new(size).range(1.0..=30_000.0).suffix(" px");
                ui.add(drag);
            }
            pixels(ui, "Gutter", &mut b.gutter);
        });
    });
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut GuideLayout) -> Outcome {
    let choice = frame(ctx, "New Guide Layout", "OK", |ui| {
        bands(ui, "Columns", "Width", &mut d.columns);
        bands(ui, "Rows", "Height", &mut d.rows);
        ui.checkbox(&mut d.margin, "Margin");
        ui.add_enabled_ui(d.margin, |ui| {
            ui.horizontal(|ui| {
                for (name, value) in ["Top", "Left", "Bottom", "Right"]
                    .into_iter()
                    .zip(&mut d.margins)
                {
                    pixels(ui, name, value);
                }
            });
        });
        ui.add_enabled(
            d.columns.on && d.columns.size.is_some(),
            egui::Checkbox::new(&mut d.center, "Center Columns"),
        );
        ui.checkbox(&mut d.clear, "Clear Existing Guides");
    });
    match choice {
        Some(true) => {
            let layout = *d;
            let s = &mut app.settings.guides;
            (s.show_guides, s.extras) = (true, true);
            if let Some(tab) = app.tab_mut() {
                tab.edit("New Guide Layout", |doc| {
                    let guides = layout.guides(doc.width as f32, doc.height as f32);
                    let marks = &mut doc.extras.marks;
                    if layout.clear {
                        marks.guides.clear();
                    }
                    for guide in guides {
                        marks.add_guide(guide);
                    }
                });
            }
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_share_the_width_inside_the_margins() {
        let layout = GuideLayout {
            columns: Bands {
                on: true,
                count: 3,
                size: None,
                gutter: 10.0,
            },
            margin: true,
            margins: [0.0, 20.0, 0.0, 20.0],
            ..GuideLayout::default()
        };
        let at: Vec<f32> = layout.guides(360.0, 200.0).iter().map(|g| g.at).collect();
        // Margins first, then the columns: (320 - 20) / 3 = 100 wide.
        assert_eq!(at[..4], [20.0, 340.0, 0.0, 200.0]);
        assert_eq!(at[4..], [20.0, 120.0, 130.0, 230.0, 240.0, 340.0]);
    }

    #[test]
    fn fixed_columns_can_be_centred() {
        let bands = Bands {
            on: true,
            count: 2,
            size: Some(50.0),
            gutter: 0.0,
        };
        assert_eq!(bands.lines(0.0, 200.0, true), [50.0, 100.0, 150.0]);
        assert_eq!(bands.lines(0.0, 200.0, false), [0.0, 50.0, 100.0]);
    }
}
