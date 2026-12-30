//! Perspective Crop: four corners are placed on something seen at an angle
//! and Enter stretches the inside into a straight rectangle.

use egui::{Color32, Context, Painter, Pos2, Rect, Stroke, Ui, pos2};
use photogon_core::transform::{Quad, perspective_crop, straight_size};

use super::overlay::handle;
use super::{Phase, Pointer};
use crate::app::PhotogonApp;
use crate::canvas::view::View;

/// What is being dragged: one corner, or the whole shape.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Corner(usize),
    All,
}

/// The four corners (top left, top right, bottom right, bottom left) and
/// the drag in progress.
#[derive(Clone, Copy, Debug)]
pub struct Corners {
    pub at: [Pos2; 4],
    drag: Option<(Drag, [Pos2; 4])>,
}

impl Corners {
    fn around(a: Pos2, b: Pos2) -> Self {
        let r = Rect::from_two_pos(a, b);
        let at = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ];
        Self { at, drag: None }
    }

    /// The corners as the core wants them.
    pub fn quad(&self) -> Quad {
        self.at.map(|p| (f64::from(p.x), f64::from(p.y)))
    }

    fn inside(&self, p: Pos2) -> bool {
        let sign = |i: usize| {
            let (a, b) = (self.at[i], self.at[(i + 1) % 4]);
            (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
        };
        (0..4).all(|i| sign(i) >= 0.0) || (0..4).all(|i| sign(i) <= 0.0)
    }
}

pub fn pointer(app: &mut PhotogonApp, view: View, p: Pointer) {
    let at = pos2(p.x, p.y);
    let anchor = pos2(app.tools.anchor.0, app.tools.anchor.1);
    let reach = 10.0 / view.scale();
    match (p.phase, app.tools.corners) {
        (Phase::Press, Some(mut c)) => {
            let near = (0..4).find(|&i| c.at[i].distance(at) <= reach);
            let grab = match near {
                Some(i) => Some(Drag::Corner(i)),
                None => c.inside(at).then_some(Drag::All),
            };
            c.drag = grab.map(|g| (g, c.at));
            if grab.is_none() {
                c = Corners::around(at, at);
                c.drag = Some((Drag::Corner(2), c.at));
            }
            app.tools.corners = Some(c);
        }
        (Phase::Press, None) => {
            let mut c = Corners::around(at, at);
            c.drag = Some((Drag::Corner(2), c.at));
            app.tools.corners = Some(c);
        }
        (Phase::Drag | Phase::Release, Some(mut c)) => {
            let delta = at - anchor;
            if let Some((grab, start)) = c.drag {
                match grab {
                    Drag::Corner(i) => c.at[i] = start[i] + delta,
                    Drag::All => c.at = start.map(|q| q + delta),
                }
                // A corner dragged out of a fresh rectangle keeps it a
                // rectangle until the corners are moved one by one.
                if grab == Drag::Corner(2) && start[0] == start[2] {
                    let keep = c.drag;
                    c = Corners::around(start[0], at);
                    c.drag = keep;
                }
            }
            if p.phase == Phase::Release {
                c.drag = None;
                let (w, h) = straight_size(&c.quad());
                let flat = c.at[0].distance(c.at[2]) < 2.0;
                app.tools.corners = (!flat && w > 1 && h > 1).then_some(c);
            } else {
                app.tools.corners = Some(c);
            }
        }
        _ => {}
    }
}

pub fn apply(app: &mut PhotogonApp, ctx: &Context) {
    let Some(quad) = app.tools.corners.take().map(|c| c.quad()) else {
        return;
    };
    let fonts = app.fonts.clone();
    app.edit_job_missing(
        ctx,
        "Perspective Crop",
        "the corners do not make a proper four-sided shape.",
        move |doc| perspective_crop(doc, &quad, &mut fonts.library()),
    );
    if let Some(tab) = app.tab_mut() {
        tab.view.fit_pending = true;
    }
}

pub fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    match app.tools.corners {
        Some(c) => {
            let (w, h) = straight_size(&c.quad());
            ui.label(format!("{w} \u{d7} {h} px"));
            if ui.button("Apply (Enter)").clicked() {
                apply(app, &ctx);
            }
            if ui.button("Cancel (Esc)").clicked() {
                app.tools.corners = None;
            }
        }
        None => {
            crate::widgets::hint(
                ui,
                "Drag a rectangle, then pull its corners onto the corners of what should be straight.",
            );
        }
    }
}

pub fn draw(painter: &Painter, view: View, c: &Corners) {
    let at = c.at.map(|p| view.to_screen(p));
    super::crop_view::shade_quad(painter, &at);
    let thin = Stroke::new(1.0, Color32::from_white_alpha(70));
    for i in 1..3 {
        let t = i as f32 / 3.0;
        let across = |a: Pos2, b: Pos2| a + (b - a) * t;
        painter.line_segment([across(at[0], at[1]), across(at[3], at[2])], thin);
        painter.line_segment([across(at[0], at[3]), across(at[1], at[2])], thin);
    }
    for i in 0..4 {
        painter.line_segment([at[i], at[(i + 1) % 4]], Stroke::new(1.0, Color32::WHITE));
        handle(painter, at[i]);
    }
}
