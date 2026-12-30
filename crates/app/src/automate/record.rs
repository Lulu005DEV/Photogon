//! Recording: the steps the person takes are written down as they happen.
//! Adjustments, filters and the like are written down where they are used;
//! everything else is worked out from what each step of the history changed.

use std::cmp::Ordering;

use photogon_core::automate::{Action, Edit, Step, derive};
use photogon_core::blend::BlendMode;
use photogon_core::{Document, LayerId, Rgba8};

use crate::app::PhotogonApp;

pub struct Recording {
    pub steps: Vec<Step>,
    /// The document the recording started in.
    tab: u64,
    /// How it was when the recording last looked.
    last: Document,
    state: u64,
    pub(super) applied: usize,
    /// Steps of the history that are written down already, and are still to
    /// come.
    awaited: usize,
    /// Frames without any sign of them.
    idle: u32,
    /// The layer the recorded steps work on.
    on: Option<LayerId>,
    /// For every step of the history: how many steps there were before it.
    pub(super) marks: Vec<(usize, usize)>,
    /// What could not be written down, by its place in the history.
    lost: Vec<(usize, String)>,
}

impl Recording {
    /// Writes down which layer comes next, if it is another one.
    fn turn_to(&mut self, doc: &Document) {
        if self.on != doc.active
            && let Some(layer) = doc.active_layer()
        {
            let pick = Edit::Pick(layer.props.name.clone());
            self.steps.push(Step::Edit(Box::new(pick)));
        }
        self.on = doc.active;
    }

    /// Takes back what steps of the history past `applied` had added.
    fn undone(&mut self, applied: usize) {
        while let Some(&(at, before)) = self.marks.last()
            && at >= applied
        {
            self.steps.truncate(before);
            self.marks.pop();
        }
        self.lost.retain(|l| l.0 < applied);
    }
}

impl PhotogonApp {
    pub fn is_recording(&self) -> bool {
        self.workspace.automation.recording.is_some()
    }

    pub fn start_recording(&mut self) {
        let Some(t) = self.tab() else {
            return;
        };
        self.workspace.automation.recording = Some(Recording {
            steps: Vec::new(),
            tab: t.id,
            last: t.doc.clone(),
            state: t.history.state(),
            applied: t.history.applied(),
            awaited: 0,
            idle: 0,
            on: t.doc.active,
            marks: Vec::new(),
            lost: Vec::new(),
        });
        self.status = "Recording. What you do in this picture is written down.".to_owned();
    }

    /// Once a frame while recording: writes down what the last step of the
    /// history did, and takes back what was undone.
    pub fn follow_recording(&mut self) {
        let fonts = self.fonts.clone();
        let Some(mut rec) = self.workspace.automation.recording.take() else {
            return;
        };
        let tab = self.tabs.iter().find(|t| t.id == rec.tab);
        if let Some(tab) = tab
            && tab.gesture_start().is_none()
            && self.preview.is_none()
            && tab.history.state() != rec.state
        {
            let applied = tab.history.applied();
            // An undone step that was replaced leaves as many as before.
            let from = match applied.cmp(&rec.applied) {
                Ordering::Greater => rec.applied,
                Ordering::Equal => applied.saturating_sub(1),
                Ordering::Less => applied,
            };
            if applied <= rec.applied {
                rec.undone(from);
                rec.on = tab.doc.active;
            }
            let labels: Vec<String> = tab.history.labels().map(str::to_owned).collect();
            let new = labels.get(from..applied).unwrap_or_default();
            if let [label] = new {
                if rec.awaited > 0 {
                    rec.awaited -= 1;
                } else {
                    let before = rec.steps.len();
                    match derive(&rec.last, &tab.doc, label, &fonts.shared()) {
                        Some(edits) => {
                            rec.marks.push((from, before));
                            let edits = edits.into_iter().map(|e| Step::Edit(Box::new(e)));
                            // A layer picked just before is part of it.
                            rec.turn_to(&rec.last.clone());
                            rec.steps.extend(edits);
                        }
                        None => rec.lost.push((from, label.clone())),
                    }
                    rec.on = tab.doc.active;
                }
            } else {
                let many = new.iter().enumerate();
                rec.lost.extend(many.map(|(i, l)| (from + i, l.clone())));
            }
            rec.last = tab.doc.clone();
            rec.state = tab.history.state();
            rec.applied = applied;
        }
        // Something that changed nothing leaves no step to wait for.
        rec.idle = if self.jobs.is_busy() || self.preview.is_some() {
            0
        } else {
            rec.idle + 1
        };
        if rec.idle > 20 {
            rec.awaited = 0;
        }
        // Picking a layer is no step of the history.
        if let Some(tab) = self.tabs.iter().find(|t| t.id == rec.tab)
            && tab.history.state() == rec.state
        {
            rec.last.active = tab.doc.active;
        }
        self.workspace.automation.recording = Some(rec);
    }

    /// Ends the recording. A recording with steps becomes a new action named
    /// from the name box (or "Action N"); the status line says what the
    /// recorder could not follow.
    pub fn stop_recording(&mut self) {
        self.follow_recording();
        let Some(recording) = self.workspace.automation.recording.take() else {
            return;
        };
        let mut lost: Vec<String> = recording.lost.into_iter().map(|l| l.1).collect();
        lost.dedup();
        if recording.steps.is_empty() {
            self.status = if lost.is_empty() {
                "Nothing was recorded, so no action was made.".to_owned()
            } else {
                format!("Nothing could be recorded of: {}.", lost.join(", "))
            };
            return;
        }
        let name = std::mem::take(&mut self.workspace.automation.name);
        let name = match name.trim() {
            "" => format!("Action {}", self.settings.actions.len() + 1),
            typed => typed.to_owned(),
        };
        let count = recording.steps.len();
        self.settings.actions.push(Action {
            name: name.clone(),
            description: String::new(),
            steps: recording.steps,
        });
        self.workspace.automation.selected = Some(self.settings.actions.len() - 1);
        self.status = if lost.is_empty() {
            format!("Recorded {count} step(s) as \"{name}\".")
        } else {
            format!(
                "Recorded {count} step(s) as \"{name}\". These could not be recorded: {}.",
                lost.join(", ")
            )
        };
    }

    /// Writes a step down, if a recording is on. The step of the history that
    /// it leads to is then known.
    pub fn record(&mut self, step: Step) {
        if !self.is_recording() {
            return;
        }
        self.follow_recording();
        let doc = self
            .workspace
            .automation
            .recording
            .as_ref()
            .and_then(|r| self.tabs.iter().find(|t| t.id == r.tab))
            .map(|t| t.gesture_start().unwrap_or(&t.doc).clone());
        if let (Some(rec), Some(doc)) = (&mut self.workspace.automation.recording, doc) {
            rec.marks.push((rec.applied, rec.steps.len()));
            rec.turn_to(&doc);
            rec.steps.push(step);
            rec.awaited += 1;
            rec.idle = 0;
        }
    }

    pub fn record_fill(&mut self, color: Rgba8, opacity: f32, blend: BlendMode, preserve: bool) {
        self.record(Step::Edit(Box::new(Edit::Fill {
            color,
            opacity,
            blend,
            preserve,
        })));
    }
}
