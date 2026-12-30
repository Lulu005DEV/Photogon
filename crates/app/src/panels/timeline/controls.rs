//! The buttons under the strip. Each change to the frames is one undo step.

use egui::{Button, ComboBox, DragValue, Ui};
use photogon_core::doc::{DEFAULT_DELAY_MS, MAX_DELAY_MS, MAX_FRAMES, MAX_TWEEN, MIN_DELAY_MS};

use super::strip::seconds;
use super::{Play, State};
use crate::session::Tab;

/// The choices of the Repeat list; any other count is shown as it is.
const REPEATS: [Option<u32>; 7] = [
    None,
    Some(1),
    Some(2),
    Some(3),
    Some(5),
    Some(10),
    Some(100),
];

fn repeat_label(loops: Option<u32>) -> String {
    match loops {
        None => "Forever".to_owned(),
        Some(1) => "Once".to_owned(),
        Some(n) => format!("{n} times"),
    }
}

/// No frames yet: how to make some.
pub fn empty(ui: &mut Ui, tab: &mut Tab, state: &mut State) {
    ui.label(
        "No frames yet. Set the layers up the way the first frame should look and press \
         New Frame, or press Frames From Layers to get a frame for each layer.",
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button("New Frame").clicked() {
            add(tab, state, 0);
        }
        let layers = tab.doc.root().len();
        if ui
            .add_enabled(layers > 0, Button::new("Frames From Layers"))
            .clicked()
        {
            from_layers(tab, state);
        }
    });
}

pub fn add(tab: &mut Tab, state: &mut State, at: usize) {
    let made = tab.edit("New Frame", |doc| doc.add_frame(at, DEFAULT_DELAY_MS));
    if let Some(i) = made {
        state.selected = i;
        state.scroll_to = true;
    }
}

pub fn from_layers(tab: &mut Tab, state: &mut State) {
    tab.edit("Make Frames From Layers", |doc| {
        doc.frames_from_layers(DEFAULT_DELAY_MS)
    });
    state.selected = 0;
    state.scroll_to = true;
}

pub fn select(tab: &mut Tab, state: &mut State, i: usize) {
    state.selected = i;
    state.scroll_to = true;
    state.play = None;
    tab.edit("Show Frame", |doc| doc.show_frame(i));
}

pub fn duplicate(tab: &mut Tab, state: &mut State, at: usize) {
    if let Some(i) = tab.edit("Duplicate Frame", |doc| doc.duplicate_frame(at)) {
        state.selected = i;
        state.scroll_to = true;
    }
}

pub fn delete(tab: &mut Tab, state: &mut State, at: usize) {
    tab.edit("Delete Frame", |doc| doc.remove_frame(at));
    state.selected = at.saturating_sub(1);
}

pub fn show(ui: &mut Ui, tab: &mut Tab, state: &mut State) {
    let count = tab.doc.extras.timeline.frames.len();
    let at = state.selected.min(count.saturating_sub(1));
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button("First Frame").clicked() {
            select(tab, state, 0);
        }
        let back = Button::new("Previous Frame");
        if ui.add_enabled(at > 0, back).clicked() {
            select(tab, state, at - 1);
        }
        if state.play.is_some() {
            if ui.button("Stop").clicked() {
                state.play = None;
            }
        } else if ui.button("Play").clicked() {
            let now = ui.ctx().input(|i| i.time);
            state.play = Some(Play::start(&tab.doc.extras.timeline, at, now));
        }
        let next = Button::new("Next Frame");
        if ui.add_enabled(at + 1 < count, next).clicked() {
            select(tab, state, at + 1);
        }
    });
    ui.horizontal_wrapped(|ui| {
        let room = count < MAX_FRAMES;
        if ui.add_enabled(room, Button::new("New Frame")).clicked() {
            add(tab, state, at + 1);
        }
        if ui
            .add_enabled(room, Button::new("Duplicate Frame"))
            .clicked()
        {
            duplicate(tab, state, at);
        }
        if ui.button("Update Frame").clicked() {
            tab.edit("Update Frame", |doc| doc.update_frame(at));
        }
        if ui.button("Delete Frame").clicked() {
            delete(tab, state, at);
        }
    });
    ui.horizontal_wrapped(|ui| {
        let left = Button::new("Move Left");
        if ui.add_enabled(at > 0, left).clicked() {
            tab.edit("Move Frame", |doc| doc.move_frame(at, at - 1));
            state.selected = at - 1;
            state.scroll_to = true;
        }
        let right = Button::new("Move Right");
        if ui.add_enabled(at + 1 < count, right).clicked() {
            tab.edit("Move Frame", |doc| doc.move_frame(at, at + 1));
            state.selected = at + 1;
            state.scroll_to = true;
        }
        if ui.button("Frames From Layers").clicked() {
            from_layers(tab, state);
        }
    });
    time_row(ui, tab, state, at);
    tween_row(ui, tab, state, at, count);
    repeat_row(ui, tab);
    let total = tab.doc.extras.timeline.duration_ms();
    ui.weak(format!(
        "{count} frame{}, {} for one play.",
        if count == 1 { "" } else { "s" },
        seconds(u32::try_from(total).unwrap_or(u32::MAX))
    ));
}

fn time_row(ui: &mut Ui, tab: &mut Tab, state: &mut State, at: usize) {
    let Some(frame) = tab.doc.extras.timeline.frames.get(at) else {
        return;
    };
    let mut ms = state.time.unwrap_or(frame.delay_ms);
    let stored = frame.delay_ms;
    ui.horizontal(|ui| {
        ui.label(format!("Frame {} stays for", at + 1));
        let drag = DragValue::new(&mut ms)
            .range(MIN_DELAY_MS..=MAX_DELAY_MS)
            .speed(5.0)
            .suffix(" ms");
        let response = ui.add(drag);
        if response.changed() {
            state.time = Some(ms);
        }
        if (response.drag_stopped() || response.lost_focus())
            && let Some(value) = state.time.take()
            && value != stored
        {
            tab.edit("Frame Time", |doc| doc.set_frame_delay(at, value));
        }
    });
}

fn tween_row(ui: &mut Ui, tab: &mut Tab, state: &mut State, at: usize, count: usize) {
    ui.horizontal(|ui| {
        ui.label("Add");
        ui.add(DragValue::new(&mut state.tween).range(1..=MAX_TWEEN));
        let tween = Button::new("Tween Frames");
        let enabled = at + 1 < count && count < MAX_FRAMES;
        if ui
            .add_enabled(enabled, tween)
            .on_hover_text(
                "Adds frames between this one and the next, changing opacity and position a \
                 step at a time. A layer shown in only one of them fades in or out.",
            )
            .clicked()
        {
            let n = state.tween;
            tab.edit("Tween Frames", |doc| doc.tween(at, n));
        }
    });
}

fn repeat_row(ui: &mut Ui, tab: &mut Tab) {
    let loops = tab.doc.extras.timeline.loops;
    ui.horizontal(|ui| {
        let label = ui.label("Repeat");
        let mut choice = loops;
        ComboBox::from_id_salt("timeline-repeat")
            .selected_text(repeat_label(loops))
            .show_ui(ui, |ui| {
                for option in REPEATS {
                    ui.selectable_value(&mut choice, option, repeat_label(option));
                }
            })
            .response
            .labelled_by(label.id);
        if choice != loops {
            tab.edit("Animation Repeat", |doc| doc.set_loops(choice));
        }
    });
}
