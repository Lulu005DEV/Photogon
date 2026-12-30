//! Filter Gallery: several filters set up together and applied, in order, as
//! one step.

use std::sync::Arc;

use egui::{Button, Ui};
use photogon_core::Document;
use photogon_core::filter::Filter;

use crate::icons::{self, Icon};
use crate::panels;

/// Every filter that can be stacked, with its starting settings.
pub type Choices = Arc<Vec<(&'static str, Filter)>>;

#[derive(Clone)]
pub struct Entry {
    pub name: &'static str,
    pub filter: Filter,
    pub on: bool,
}

#[derive(Clone)]
pub struct Gallery {
    pub items: Vec<Entry>,
    pub selected: usize,
    pub(super) choices: Choices,
    /// A small copy of the layer to show each effect on.
    pub(super) sample: Option<Arc<Document>>,
    /// The next effect picked is added, not put in place of the chosen one.
    pub(super) adding: bool,
}

impl Gallery {
    pub fn new(choices: Choices) -> Self {
        Self {
            items: Vec::new(),
            selected: 0,
            choices,
            sample: None,
            adding: true,
        }
    }

    pub(super) fn pick(&mut self, name: &'static str, filter: Filter) {
        let entry = Entry {
            name,
            filter,
            on: true,
        };
        if self.adding || self.items.is_empty() {
            self.items.push(entry);
            self.selected = self.items.len() - 1;
        } else if let Some(now) = self.items.get_mut(self.selected) {
            *now = entry;
        }
        self.adding = false;
    }
}

/// The settings of the chosen effect, and the stack below them.
pub fn settings(ui: &mut Ui, g: &mut Gallery) -> bool {
    let mut changed = false;
    if g.items.is_empty() {
        ui.weak("Pick an effect to begin. Effects are applied from the bottom up.");
        return false;
    }
    g.selected = g.selected.min(g.items.len() - 1);
    if let Some(e) = g.items.get_mut(g.selected) {
        ui.strong(e.name);
        changed |= panels::filter::controls(ui, &mut e.filter);
    }
    ui.add_space(6.0);
    ui.separator();
    ui.horizontal(|ui| {
        let tip = "New effect layer: the next effect you pick is added";
        if icons::button(ui, Icon::Plus, tip, g.adding, 24.0).clicked() {
            g.adding = !g.adding;
        }
        if icons::button(ui, Icon::Trash, "Delete effect layer", false, 24.0).clicked() {
            g.items.remove(g.selected);
            g.selected = g.selected.saturating_sub(1);
            changed = true;
        }
    });
    changed | stack(ui, g)
}

/// The effects in use, the last applied on top.
fn stack(ui: &mut Ui, g: &mut Gallery) -> bool {
    let (mut changed, mut swap) = (false, None);
    let count = g.items.len();
    for i in (0..count).rev() {
        let e = &mut g.items[i];
        ui.horizontal(|ui| {
            let eye = if e.on { Icon::Eye } else { Icon::EyeOff };
            if icons::button(ui, eye, "Show this effect", false, 22.0).clicked() {
                e.on = !e.on;
                changed = true;
            }
            if ui.selectable_label(g.selected == i, e.name).clicked() {
                g.selected = i;
                g.adding = false;
            }
            for (label, tip, to) in [
                ("⏶", "Apply this effect later", i.checked_add(1)),
                ("⏷", "Apply this effect sooner", i.checked_sub(1)),
            ] {
                let to = to.filter(|t| *t < count);
                let button = Button::new(label).small();
                if ui
                    .add_enabled(to.is_some(), button)
                    .on_hover_text(tip)
                    .clicked()
                {
                    swap = to.map(|t| (i, t));
                }
            }
        });
    }
    if let Some((a, b)) = swap {
        g.items.swap(a, b);
        g.selected = b;
        changed = true;
    }
    changed
}
