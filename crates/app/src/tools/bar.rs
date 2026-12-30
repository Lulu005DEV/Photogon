//! The options bar for the current tool.

use egui::{Checkbox, Ui};
use photogon_core::paint::{HealMode, SAMPLE_SIZES, SampleFrom, Scope};

use super::{Options, Tool};
use crate::app::PhotogonApp;

pub use super::bar_brush::percent;
pub(super) use super::bar_brush::{Kind, blend_mode, brush, pick, portion};

/// How many pixels are averaged, shared by the Eyedropper and the Magic Wand.
pub(super) fn sample_size(ui: &mut Ui, o: &mut Options) {
    let sizes: Vec<(i32, String)> = SAMPLE_SIZES
        .iter()
        .map(|&n| match n {
            1 => (1, "Point Sample".to_owned()),
            n => (n, format!("{n} by {n} Average")),
        })
        .collect();
    let named: Vec<(i32, &str)> = sizes.iter().map(|s| (s.0, s.1.as_str())).collect();
    pick(ui, "Sample Size", &mut o.sample_size, &named);
}

/// The Eyedropper: how much it averages, what it looks at, and the ring.
fn sampling(ui: &mut Ui, o: &mut Options) {
    sample_size(ui, o);
    let scope = |from, no_adjustments| Scope {
        from,
        no_adjustments,
    };
    let scopes = [
        (scope(SampleFrom::Current, false), "Current Layer"),
        (scope(SampleFrom::Below, false), "Current & Below"),
        (scope(SampleFrom::All, false), "All Layers"),
        (scope(SampleFrom::All, true), "All Layers no Adjustments"),
        (
            scope(SampleFrom::Below, true),
            "Current & Below no Adjustments",
        ),
    ];
    pick(ui, "Sample", &mut o.sample_scope, &scopes);
    ui.checkbox(&mut o.sample_ring, "Show Sampling Ring");
}

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    super::brush_picker::button(app, ui);
    let o = &mut app.tools.options;
    match app.tools.current {
        Tool::Brush => {
            brush(ui, &mut o.brush, Kind::Brush);
        }
        Tool::Pencil => {
            brush(ui, &mut o.pencil, Kind::Pencil);
        }
        Tool::Eraser => super::erasers::bar(app, ui),
        Tool::BackgroundEraser => super::erasers::background(app, ui),
        Tool::MagicEraser => super::erasers::magic_bar(app, ui),
        Tool::ColorReplace => super::erasers::replace(app, ui),
        Tool::Blur | Tool::Sharpen | Tool::Smudge | Tool::Dodge | Tool::Burn | Tool::Sponge => {
            super::touch_up::bar(app, ui)
        }
        Tool::MixerBrush => super::mixing::bar(app, ui),
        Tool::HistoryBrush | Tool::ArtHistoryBrush => super::history_brush::bar(app, ui),
        Tool::Fill => super::pattern_bar::fill(app, ui),
        Tool::PatternStamp => super::pattern_bar::stamp(app, ui),
        Tool::Gradient => super::gradient_bar::show(app, ui),
        Tool::Eyedropper => {
            sampling(ui, o);
        }
        Tool::Move => {
            super::move_bar::show(app, ui);
        }
        Tool::Crop => super::crop_bar::show(app, ui, &ctx),
        Tool::PerspectiveCrop => super::perspective::bar(app, ui),
        Tool::ColorSampler => super::marking_bar::sampler(app, ui),
        Tool::Ruler => super::marking_bar::ruler(app, ui),
        Tool::Count => super::marking_bar::count(app, ui),
        Tool::Note => super::notes::bar(app, ui),
        Tool::Slice => super::slicing_view::bar_slice(app, ui),
        Tool::Frame => super::box_bar::frame(app, ui),
        Tool::Artboard => super::box_bar::artboard(app, ui),
        Tool::SliceSelect => super::slicing_view::bar_select(app, ui),
        Tool::RectSelect
        | Tool::EllipseSelect
        | Tool::Lasso
        | Tool::PolyLasso
        | Tool::SingleRow
        | Tool::SingleColumn
        | Tool::Wand => super::bar_select::show(app, ui),
        Tool::MagneticLasso
        | Tool::QuickSelect
        | Tool::SelectionBrush
        | Tool::ObjectSelect
        | Tool::AdjustBrush => super::bar_pick::show(app, ui),
        Tool::Text | Tool::TypeMask | Tool::VerticalText | Tool::VerticalTypeMask => {
            super::type_bar::show(app, ui);
        }
        Tool::Stamp | Tool::Heal => {
            if app.tools.current == Tool::Heal {
                brush(ui, &mut o.heal, Kind::Plain);
                pick(ui, "Mode", &mut o.heal_mode, &HealMode::ALL);
            } else {
                brush(ui, &mut o.stamp, Kind::Copy);
            }
            ui.checkbox(&mut o.clone_aligned, "Aligned");
            pick(ui, "Sample", &mut o.clone_scope.from, &SampleFrom::ALL);
            let wider = o.clone_scope.from != SampleFrom::Current;
            let ignore = Checkbox::new(
                &mut o.clone_scope.no_adjustments,
                "Ignore Adjustment Layers",
            );
            ui.add_enabled(wider, ignore)
                .on_disabled_hover_text("Current Layer never includes them.");
            crate::widgets::hint(ui, "Alt-click sets the source");
        }
        Tool::SpotHeal | Tool::Remove => super::spot::bar(app, ui),
        Tool::Patch | Tool::ContentMove => super::carry::bar(app, ui),
        Tool::RedEye => super::red_eye::bar(app, ui),
        Tool::Pen
        | Tool::FreeformPen
        | Tool::CurvaturePen
        | Tool::AddAnchor
        | Tool::DeleteAnchor
        | Tool::ConvertPoint
        | Tool::PathSelect
        | Tool::DirectSelect => super::pen_view::bar(app, ui),
        Tool::Rectangle
        | Tool::Ellipse
        | Tool::Triangle
        | Tool::Polygon
        | Tool::Line
        | Tool::CustomShape => super::shape_bar::show(app, ui),
        Tool::Hand | Tool::Zoom => super::view_bar::show(app, ui),
        Tool::RotateView => super::rotate_view::bar(app, ui),
    }
}
