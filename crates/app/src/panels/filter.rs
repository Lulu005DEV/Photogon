//! Controls for each filter.

use crate::widgets::Slider;
use egui::Ui;
use photogon_core::filter::Filter;

fn slider<N: egui::emath::Numeric>(ui: &mut Ui, label: &str, v: &mut N, low: N, high: N) {
    ui.add(Slider::new(v, low..=high).text(label));
}

fn radius(ui: &mut Ui, v: &mut f32) {
    ui.add(
        Slider::new(v, 0.3..=250.0)
            .logarithmic(true)
            .text("Radius (px)"),
    );
}

/// A fraction shown as a percentage.
fn percent(ui: &mut Ui, label: &str, v: &mut f32, low: f32, high: f32) {
    let mut shown = *v * 100.0;
    slider(ui, label, &mut shown, low, high);
    *v = shown / 100.0;
}

pub fn controls(ui: &mut Ui, filter: &mut Filter) -> bool {
    let before = *filter;
    match filter {
        Filter::GaussianBlur { radius: r } | Filter::HighPass { radius: r } => radius(ui, r),
        Filter::BoxBlur { radius } => slider(ui, "Radius (px)", radius, 1, 250),
        Filter::MotionBlur { angle, distance } => {
            slider(ui, "Angle", angle, -180.0, 180.0);
            slider(ui, "Distance (px)", distance, 2, 400);
        }
        Filter::Sharpen { amount } => percent(ui, "Amount %", amount, 1.0, 500.0),
        Filter::UnsharpMask {
            radius: r,
            amount,
            threshold,
        } => {
            percent(ui, "Amount %", amount, 1.0, 500.0);
            radius(ui, r);
            slider(ui, "Threshold", threshold, 0, 255);
        }
        Filter::AddNoise {
            amount,
            gaussian,
            monochrome,
        } => {
            percent(ui, "Amount %", amount, 0.5, 100.0);
            ui.checkbox(gaussian, "Gaussian distribution");
            ui.checkbox(monochrome, "Monochrome");
            ui.weak("As strong as Photoshop's; the grain itself falls differently.");
        }
        Filter::Median { radius } => slider(ui, "Radius (px)", radius, 1, 12),
        Filter::Mosaic { cell } => slider(ui, "Cell size (px)", cell, 2, 200),
        Filter::Emboss {
            angle,
            height,
            amount,
        } => {
            slider(ui, "Angle", angle, -180.0, 180.0);
            slider(ui, "Height (px)", height, 1.0, 20.0);
            percent(ui, "Amount %", amount, 1.0, 500.0);
        }
        Filter::Vignette { amount } => percent(ui, "Amount %", amount, -100.0, 100.0),
        Filter::FindEdges => {
            ui.weak("No settings.");
        }
        Filter::Fx(fx) => {
            super::fx_controls::controls(ui, fx);
        }
    }
    *filter != before
}
