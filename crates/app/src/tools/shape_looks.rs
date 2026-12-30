//! The Fill and Stroke controls of the shape and Pen tools. They show and
//! change the active shape layer, and what the next shape starts with.

use egui::{
    Color32, DragValue, Popup, PopupCloseBehavior, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, vec2,
};
use photogon_core::color::Rgba8;
use photogon_core::doc::{ShapeSpec, StrokeStyle};
use photogon_core::fill::{ColorRamp, Fill, GradientFill, Pattern, PatternFill};
use photogon_core::{LayerId, LayerKind};

use super::path_place::active_shape;
use super::shape_stroke::stroke_type;
use crate::app::PhotogonApp;
use crate::color_picker::{color_box, is_open};
use crate::dialogs::{style_pattern, style_widgets as widgets};
use crate::icons::{self, Icon};
use crate::panels::{gradient_swatch, vector::update_shape};
use crate::theme;

/// A color, gradient or pattern, or nothing at all.
#[derive(Clone, Debug, PartialEq)]
struct Ink {
    on: bool,
    fill: Fill,
}

/// The shape layer the controls show, if one is active.
pub fn layer_spec(app: &PhotogonApp) -> Option<(LayerId, ShapeSpec)> {
    let tab = app.tab()?;
    let id = active_shape(tab)?;
    match &tab.doc.layer(id)?.props.kind {
        LayerKind::Shape(s) => Some((id, s.as_ref().clone())),
        _ => None,
    }
}

/// A small picture of what is inside or along a shape.
fn swatch(ui: &mut Ui, name: &str, ink: &Ink) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(30.0, 20.0), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, name));
    let painter = ui.painter();
    match (&ink.fill, ink.on) {
        (_, false) => {
            painter.rect_filled(rect, 2.0, Color32::WHITE);
            let red = Stroke::new(1.6, Color32::from_rgb(214, 40, 40));
            painter.line_segment([rect.left_bottom(), rect.right_top()], red);
        }
        (Fill::Solid(c), _) => crate::color_picker::paint_color(painter, rect, *c),
        (Fill::Gradient(g), _) => gradient_swatch::paint(painter, rect, &g.ramp),
        (Fill::Pattern(_), _) => {
            painter.rect_filled(rect, 2.0, Color32::from_gray(225));
            for i in 0..6 {
                for j in (i % 2..4).step_by(2) {
                    let at = rect.min + vec2(i as f32 * 5.0, j as f32 * 5.0);
                    let cell = Rect::from_min_size(at, vec2(5.0, 5.0));
                    painter.rect_filled(cell, 0.0, Color32::from_gray(120));
                }
            }
        }
    }
    let edge = if response.hovered() {
        Stroke::new(1.5, theme::accent())
    } else {
        Stroke::new(1.0, theme::text_dim())
    };
    painter.rect_stroke(rect, 2.0, edge, StrokeKind::Inside);
    response.on_hover_text(name)
}

/// The swatch and the box of controls it opens.
fn ink_button(ui: &mut Ui, name: &str, ink: &mut Ink, base: Rgba8, back: Rgba8, lib: &[Pattern]) {
    let response = swatch(ui, name, ink);
    let close = if is_open(ui.ctx()) {
        PopupCloseBehavior::IgnoreClicks
    } else {
        PopupCloseBehavior::CloseOnClickOutside
    };
    Popup::menu(&response).close_behavior(close).show(|ui| {
        ui.set_min_width(230.0);
        ui.horizontal(|ui| {
            if ui.selectable_label(!ink.on, "None").clicked() {
                ink.on = false;
            }
            let kind = ink.on.then_some(&ink.fill);
            let solid = matches!(kind, Some(Fill::Solid(_)));
            let gradient = matches!(kind, Some(Fill::Gradient(_)));
            let pattern = matches!(kind, Some(Fill::Pattern(_)));
            if ui.selectable_label(solid, "Solid Color").clicked() && !solid {
                (ink.on, ink.fill) = (true, Fill::Solid(base));
            }
            if ui.selectable_label(gradient, "Gradient").clicked() && !gradient {
                let ramp = ColorRamp::two(base, back);
                ink.fill = Fill::Gradient(GradientFill {
                    ramp,
                    ..GradientFill::default()
                });
                ink.on = true;
            }
            if ui.selectable_label(pattern, "Pattern").clicked() && !pattern {
                (ink.on, ink.fill) = (true, Fill::Pattern(PatternFill::default()));
            }
        });
        if !ink.on {
            return;
        }
        ui.separator();
        match &mut ink.fill {
            Fill::Solid(c) => {
                ui.horizontal(|ui| {
                    ui.label("Color");
                    color_box(ui, &format!("{name} color"), c);
                });
            }
            Fill::Gradient(g) => widgets::gradient(ui, "Gradient", g),
            Fill::Pattern(p) => style_pattern::pattern(ui, "Pattern", p, lib),
        }
    });
}

/// Fill, Stroke, its width and its type.
pub fn show(app: &mut PhotogonApp, ui: &mut Ui, line: bool) {
    let (fg, bg) = (app.foreground, app.background);
    let layer = layer_spec(app);
    let patterns = app
        .tab()
        .map(|t| t.doc.extras.patterns.clone())
        .unwrap_or_default();
    let o = &app.tools.options.shape;
    let solid = |paint: &Option<Fill>, c: Rgba8| paint.clone().unwrap_or(Fill::Solid(c));
    let (mut fill, mut edge, mut style) = match &layer {
        Some((_, s)) => {
            let style = s.stroke.unwrap_or(o.stroke_style(o.stroke_color));
            let fill = Ink {
                on: s.fill.is_some(),
                fill: solid(&s.paint, s.fill.unwrap_or(fg)),
            };
            let edge = Ink {
                on: s.stroke.is_some(),
                fill: solid(&s.stroke_paint, style.color),
            };
            (fill, edge, style)
        }
        None => (
            Ink {
                on: o.fill,
                fill: solid(&o.paint, fg),
            },
            Ink {
                on: o.stroke,
                fill: solid(&o.stroke_paint, o.stroke_color),
            },
            o.stroke_style(o.stroke_color),
        ),
    };
    let before = (fill.clone(), edge.clone(), style);
    if !line {
        ui.label("Fill:");
        ink_button(ui, "Fill", &mut fill, fg, bg, &patterns);
    }
    ui.label("Stroke:");
    ink_button(ui, "Stroke", &mut edge, style.color, bg, &patterns);
    let width = DragValue::new(&mut style.width)
        .range(0.1..=1200.0)
        .suffix(" px")
        .speed(0.25);
    let response = ui.add(width);
    let value = f64::from(style.width);
    crate::panels::named::number(response, "Stroke width", value);
    let kind = icons::button(ui, Icon::StrokeType, "Stroke Type", false, 24.0);
    Popup::menu(&kind)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| stroke_type(ui, &mut style));
    if (fill.clone(), edge.clone(), style) == before {
        return;
    }
    if let Fill::Solid(c) = edge.fill {
        style.color = c;
    }
    keep(app, &fill, &edge, style, before.0 != fill);
    if let Some((id, mut spec)) = layer {
        if !line {
            spec.fill = fill.on.then_some(match &fill.fill {
                Fill::Solid(c) => *c,
                _ => spec.fill.unwrap_or(fg),
            });
            spec.paint = Some(fill.fill).filter(|f| !matches!(f, Fill::Solid(_)));
        }
        spec.stroke = edge.on.then_some(style);
        spec.stroke_paint = Some(edge.fill).filter(|f| !matches!(f, Fill::Solid(_)));
        update_shape(app, id, spec);
    }
}

/// Remembers the look for the next shape. A solid fill is the foreground
/// color.
fn keep(app: &mut PhotogonApp, fill: &Ink, edge: &Ink, style: StrokeStyle, filled: bool) {
    let o = &mut app.tools.options.shape;
    if filled {
        o.fill = fill.on;
        o.paint = Some(fill.fill.clone()).filter(|f| !matches!(f, Fill::Solid(_)));
        if let (Fill::Solid(c), true) = (&fill.fill, fill.on) {
            app.foreground = *c;
        }
    }
    let o = &mut app.tools.options.shape;
    o.stroke = edge.on;
    o.stroke_paint = Some(edge.fill.clone()).filter(|f| !matches!(f, Fill::Solid(_)));
    o.stroke_color = style.color;
    (o.stroke_width, o.cap, o.join) = (style.width, style.cap, style.join);
    (o.align, o.dash) = (style.align, style.dash);
}
