//! Writing down adjustments and filters where they are used.

use photogon_core::automate::Step;
use photogon_core::doc::SmartWork;

use crate::app::PhotogonApp;
use crate::dialogs::Effect;

impl PhotogonApp {
    /// Writes down something that was done to a layer the way a smart filter
    /// does it.
    pub fn record_work(&mut self, work: &SmartWork) {
        if self.is_recording() {
            self.record(match work {
                SmartWork::Adjust(a) => Step::Adjust((**a).clone()),
                SmartWork::Filter(f) => Step::Filter(*f),
                SmartWork::Develop(d) => Step::Develop(Box::new(d.camera_raw.clone())),
                SmartWork::Large(large) => Step::Large(large.clone()),
                // Strokes belong to one picture.
                SmartWork::Liquify(_) => return,
            });
        }
    }

    /// Writes down an adjustment or filter that was just applied. One on a
    /// mask is not written down: an action works on pixels.
    pub fn record_effect(&mut self, effect: &Effect, on_mask: bool) {
        if on_mask || !self.is_recording() {
            return;
        }
        match effect {
            Effect::Adjust(a) => self.record(Step::Adjust(a.clone())),
            Effect::Filter(f) => self.record(Step::Filter(*f)),
            Effect::Stack(gallery) => {
                let items = gallery.items.iter().filter(|e| e.on);
                let mut steps: Vec<Step> = items.map(|i| Step::Filter(i.filter)).collect();
                let last = steps.pop();
                // All of them are one step of the history.
                if let Some(rec) = &mut self.workspace.automation.recording {
                    rec.marks.push((rec.applied, rec.steps.len()));
                    rec.steps.extend(steps);
                }
                if let Some(step) = last {
                    self.record(step);
                }
            }
        }
    }
}
