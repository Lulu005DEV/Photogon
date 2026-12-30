//! Turns egui pointer input on the canvas into tool events in document space.

use egui::{Event, PointerButton, Pos2, Response, Ui};

use photogon_core::paint::Pen;

use super::stylus::{self, MOUSE};
use crate::canvas::view::View;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Press,
    Drag,
    Release,
}

#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    /// Position in document pixels.
    pub x: f32,
    pub y: f32,
    pub phase: Phase,
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
    /// The press came right after a click in the same place, or the release
    /// ended a real double-click: a second press that drags is not one.
    pub double: bool,
    /// Pen pressure, 0 to 1. A mouse reports 1.
    pub pressure: f32,
    /// The pressure comes from a real pen.
    pub pen: bool,
    /// What else that pen tells: its lean, turn and wheel.
    pub stylus: Pen,
}

impl Pointer {
    /// The mouse at a place, with no keys held.
    pub fn at(phase: Phase, x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            phase,
            shift: false,
            alt: false,
            ctrl: false,
            double: false,
            pressure: 1.0,
            pen: false,
            stylus: MOUSE,
        }
    }
}

/// What the pen is pressing with after `events`: `Some(force)` while a pen
/// or finger is down and reports force, `None` otherwise. `current` is the
/// answer from before these events.
pub fn pen_pressure(events: &[Event], current: Option<f32>) -> Option<f32> {
    let mut now = current;
    for event in events {
        if let Event::Touch { phase, force, .. } = event {
            now = match phase {
                egui::TouchPhase::Start | egui::TouchPhase::Move => {
                    force.map(|f| f.clamp(0.0, 1.0))
                }
                egui::TouchPhase::End | egui::TouchPhase::Cancel => None,
            };
        }
    }
    now
}

/// The last click on the picture, so that a tool hears of a double-click as
/// its second press begins. egui only tells once that press has ended.
#[derive(Clone, Copy, Default)]
struct Clicks {
    /// When and where the last click ended.
    last: Option<(f64, Pos2)>,
    /// The press going on now is the second of a double-click.
    double: bool,
}

impl Clicks {
    fn id() -> egui::Id {
        egui::Id::unique("photogon-canvas-clicks")
    }

    /// `begins` in the frame a press begins.
    fn of(ui: &Ui, begins: bool) -> Self {
        let mut clicks: Self = ui.data(|d| d.get_temp(Self::id())).unwrap_or_default();
        if begins {
            let (now, at) = ui.input(|i| (i.time, i.pointer.press_origin()));
            let options = ui.ctx().options(|o| o.input_options);
            clicks.double = clicks.last.zip(at).is_some_and(|((time, spot), at)| {
                now - time <= options.max_double_click_delay
                    && spot.distance(at) <= options.max_click_dist
            });
        }
        clicks
    }

    fn keep(mut self, ui: &Ui, response: &Response) {
        if response.clicked_by(PointerButton::Primary) {
            let ended = ui.input(|i| i.pointer.latest_pos().map(|p| (i.time, p)));
            // A third click begins anew.
            self.last = ended.filter(|_| !self.double);
        } else if response.drag_stopped_by(PointerButton::Primary) {
            self.last = None;
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.double = false;
        }
        ui.data_mut(|d| d.insert_temp(Self::id(), self));
    }
}

/// Events for this frame. `pressed` is whether a tool drag is already active.
pub fn collect(ui: &Ui, response: &Response, view: View, pressed: bool) -> Vec<Pointer> {
    let (down, latest, origin, modifiers, events) = ui.input(|i| {
        (
            i.pointer.button_down(PointerButton::Primary),
            i.pointer.latest_pos(),
            i.pointer.press_origin(),
            i.modifiers,
            i.events.clone(),
        )
    });
    let clicks = Clicks::of(ui, down && !pressed && response.is_pointer_button_down_on());
    let twice = response.double_clicked();
    clicks.keep(ui, response);
    let key = egui::Id::unique("photogon-pen-pressure");
    let held: Option<f32> = ui.data(|d| d.get_temp(key)).flatten();
    let stylus = stylus::now(ui.ctx());
    let told = stylus.map(|s| s.pen.pressure).filter(|_| down);
    let touched = pen_pressure(&events, held);
    let pressure = touched.or(told);
    ui.data_mut(|d| d.insert_temp(key, touched));
    let make = |screen: Pos2, phase: Phase| {
        let p = view.to_doc(screen);
        Pointer {
            x: p.x,
            y: p.y,
            phase,
            shift: modifiers.shift,
            alt: modifiers.alt,
            ctrl: modifiers.command,
            double: twice || clicks.double && phase == Phase::Press,
            pressure: pressure.unwrap_or(1.0),
            pen: pressure.is_some(),
            stylus: stylus.map_or(MOUSE, |s| s.pen),
        }
    };
    let mut out = Vec::new();
    let moves = events.iter().filter_map(|e| match e {
        Event::PointerMoved(p) => Some(*p),
        _ => None,
    });
    if pressed {
        // Every move this frame, so fast strokes stay smooth.
        out.extend(moves.map(|p| make(p, Phase::Drag)));
        if !down && let Some(p) = latest {
            out.push(make(p, Phase::Release));
        }
    } else if down && response.is_pointer_button_down_on() {
        if let Some(start) = origin {
            out.push(make(start, Phase::Press));
            if let Some(p) = latest.filter(|p| *p != start) {
                out.push(make(p, Phase::Drag));
            }
        }
    } else if response.clicked_by(PointerButton::Primary)
        && let Some(p) = response.interact_pointer_pos()
    {
        // Pressed and released within a single frame.
        out.push(make(p, Phase::Press));
        out.push(make(p, Phase::Release));
    }
    out
}
