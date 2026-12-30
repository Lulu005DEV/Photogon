//! A click with a shape tool asks for the size of the new shape.

use egui::{Context, DragValue, Ui};

use super::{Outcome, frame};
use crate::app::PhotogonApp;
use crate::tools::{Tool, shaping};

pub struct CreateShape {
    tool: Tool,
    at: (f32, f32),
    w: f32,
    h: f32,
    centered: bool,
}

impl CreateShape {
    pub fn new(app: &PhotogonApp, at: (f32, f32)) -> Self {
        let last = app.tools.options.shape.fixed;
        Self {
            tool: app.tools.current,
            at,
            w: last[0],
            h: last[1],
            centered: false,
        }
    }
}

fn size(ui: &mut Ui, name: &str, value: &mut f32) {
    let label = ui.label(name);
    let drag = DragValue::new(value).range(1.0..=30_000.0).suffix(" px");
    ui.add(drag).labelled_by(label.id);
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, d: &mut CreateShape) -> Outcome {
    let title = format!("Create {}", d.tool.label());
    let choice = frame(ctx, &title, "OK", |ui| {
        ui.horizontal(|ui| {
            size(ui, "Width", &mut d.w);
            size(ui, "Height", &mut d.h);
        });
        let o = &mut app.tools.options.shape;
        if matches!(d.tool, Tool::Rectangle | Tool::Triangle | Tool::Polygon) {
            size_radius(ui, &mut o.radius);
        }
        if d.tool == Tool::Polygon {
            ui.horizontal(|ui| {
                let label = ui.label("Number of sides");
                ui.add(DragValue::new(&mut o.sides).range(3..=100))
                    .labelled_by(label.id);
            });
        }
        ui.checkbox(&mut d.centered, "From Center");
    });
    match choice {
        Some(true) => {
            app.tools.options.shape.fixed = [d.w, d.h];
            let (mut x, mut y) = d.at;
            if d.centered {
                (x, y) = (x - d.w / 2.0, y - d.h / 2.0);
            }
            if app.tools.current == d.tool {
                shaping::create(app, (x, y), d.w, d.h);
            }
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}

fn size_radius(ui: &mut Ui, radius: &mut f32) {
    ui.horizontal(|ui| {
        let label = ui.label("Corner radius");
        let drag = DragValue::new(radius).range(0.0..=5000.0).suffix(" px");
        ui.add(drag).labelled_by(label.id);
    });
}
