//! How to open an SVG or a PDF: the size to draw it at, and the pages.

use std::path::PathBuf;

use egui::{Context, DragValue, RadioButton, Ui};
use photogon_core::doc::MAX_EDGE;
use photogon_core::io::{ImportOptions, Probe, pdf, svg};

use super::{Outcome, frame};
use crate::app::PhotogonApp;

pub struct ImportDialog {
    pub path: PathBuf,
    pub probe: Probe,
    /// SVG: the width to draw at, in pixels.
    pub width: u32,
    /// PDF: pixels to the inch.
    pub dpi: f32,
    /// PDF: every page, a layer each; otherwise just `page`.
    pub all_pages: bool,
    /// PDF: the page to open, from 1.
    pub page: usize,
}

impl ImportDialog {
    pub fn new(path: PathBuf, probe: Probe) -> Self {
        let width = match &probe {
            Probe::Svg { width, .. } => width.round().clamp(1.0, MAX_EDGE as f32) as u32,
            Probe::Pdf { .. } => 0,
        };
        Self {
            path,
            probe,
            width,
            dpi: 150.0,
            all_pages: false,
            page: 1,
        }
    }

    pub fn options(&self) -> ImportOptions {
        ImportOptions {
            svg: svg::Options {
                width: Some(self.width.max(1)),
            },
            pdf: pdf::Options {
                dpi: self.dpi,
                pages: if self.all_pages {
                    pdf::Pages::All
                } else {
                    pdf::Pages::One(self.page.saturating_sub(1))
                },
            },
            ..ImportOptions::default()
        }
    }

    /// The size the picture will have: one page, or the largest page.
    fn pixels(&self) -> (u32, u32) {
        match &self.probe {
            Probe::Svg { width, height } => {
                let scale = self.width as f32 / width.max(1.0);
                (self.width, (height * scale).round().max(1.0) as u32)
            }
            Probe::Pdf { pages } => {
                let scale = self.dpi / 72.0;
                let chosen: Vec<_> = if self.all_pages {
                    pages.iter().collect()
                } else {
                    pages.get(self.page.saturating_sub(1)).into_iter().collect()
                };
                let (w, h) = chosen
                    .iter()
                    .fold((0.0f32, 0.0f32), |(w, h), p| (w.max(p.0), h.max(p.1)));
                ((w * scale) as u32, (h * scale) as u32)
            }
        }
    }

    fn too_big(&self) -> bool {
        let (w, h) = self.pixels();
        let pages = match (&self.probe, self.all_pages) {
            (Probe::Pdf { pages }, true) => pages.len().max(1) as u64,
            _ => 1,
        };
        w > MAX_EDGE.min(65_535)
            || h > MAX_EDGE.min(65_535)
            || u64::from(w) * u64::from(h) * pages > svg::MAX_PIXELS
    }
}

fn number(ui: &mut Ui, name: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        let label = ui.label(name);
        ui.add(DragValue::new(value).range(range).max_decimals(0))
            .labelled_by(label.id);
    });
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut ImportDialog) -> Outcome {
    let title = match dialog.probe {
        Probe::Svg { .. } => "Open SVG",
        Probe::Pdf { .. } => "Open PDF",
    };
    let blocked = dialog.too_big();
    let choice = frame(ctx, title, "Open", |ui| {
        ui.label(super::super::files::file_name(&dialog.path));
        ui.add_space(4.0);
        match dialog.probe.clone() {
            Probe::Svg { width, height } => {
                ui.weak(format!(
                    "The file asks for {width:.0} × {height:.0} pixels."
                ));
                ui.horizontal(|ui| {
                    let label = ui.label("Width (pixels)");
                    ui.add(DragValue::new(&mut dialog.width).range(1..=MAX_EDGE))
                        .labelled_by(label.id);
                });
                ui.weak("It is drawn once at this size and is not kept as vector.");
            }
            Probe::Pdf { pages } => {
                ui.weak(format!("{} page(s).", pages.len()));
                ui.horizontal(|ui| {
                    if ui
                        .add(RadioButton::new(!dialog.all_pages, "One page"))
                        .clicked()
                    {
                        dialog.all_pages = false;
                    }
                    let mut page = dialog.page as f32;
                    let label = ui.label("Page");
                    if ui
                        .add_enabled(
                            !dialog.all_pages,
                            DragValue::new(&mut page)
                                .range(1.0..=pages.len().max(1) as f32)
                                .max_decimals(0),
                        )
                        .labelled_by(label.id)
                        .changed()
                    {
                        dialog.page = page as usize;
                    }
                });
                if ui
                    .add(RadioButton::new(
                        dialog.all_pages,
                        "All pages, one layer each",
                    ))
                    .clicked()
                {
                    dialog.all_pages = true;
                }
                number(
                    ui,
                    "Resolution (pixels per inch)",
                    &mut dialog.dpi,
                    10.0..=1200.0,
                );
                ui.weak("Pages are drawn on white paper. BASIC: simple documents come out well; fonts, transparency and color may differ from Acrobat.");
            }
        }
        let (w, h) = dialog.pixels();
        ui.label(format!("Picture size: {w} × {h} pixels"));
        if blocked {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "That is too large. Lower the size or the resolution.",
            );
        }
    });
    match choice {
        Some(true) if !blocked => {
            let ctx = ctx.clone();
            app.open_with(&ctx, dialog.path.clone(), dialog.options());
            Outcome::Close
        }
        Some(true) => Outcome::Keep,
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
