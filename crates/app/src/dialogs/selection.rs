//! Save Selection and Load Selection.

use egui::{Context, Ui};
use photogon_core::doc::{ChannelId, Document};
use photogon_core::select::SelectOp;

use super::{Outcome, frame};
use crate::app::PhotogonApp;

pub enum SelectionDialog {
    Save {
        target: Option<ChannelId>,
        op: SelectOp,
        choices: Vec<(ChannelId, String)>,
    },
    Load {
        id: ChannelId,
        op: SelectOp,
        invert: bool,
        choices: Vec<(ChannelId, String)>,
    },
}

fn choices(doc: &Document) -> Vec<(ChannelId, String)> {
    doc.channels()
        .iter()
        .map(|c| (c.id, c.name.clone()))
        .collect()
}

fn op_label(op: SelectOp) -> &'static str {
    match op {
        SelectOp::Replace => "Replace",
        SelectOp::Add => "Add to",
        SelectOp::Subtract => "Subtract from",
        SelectOp::Intersect => "Intersect with",
    }
}

fn op_combo(ui: &mut Ui, op: &mut SelectOp) {
    crate::widgets::ComboBox::from_label("Operation")
        .selected_text(op_label(*op))
        .show_ui(ui, |ui| {
            for o in [
                SelectOp::Replace,
                SelectOp::Add,
                SelectOp::Subtract,
                SelectOp::Intersect,
            ] {
                ui.selectable_value(op, o, op_label(o));
            }
        });
}

impl SelectionDialog {
    pub fn save(doc: &Document, target: Option<ChannelId>) -> Self {
        Self::Save {
            target,
            op: SelectOp::Add,
            choices: choices(doc),
        }
    }

    pub fn load(doc: &Document, id: ChannelId) -> Self {
        Self::Load {
            id,
            op: SelectOp::Replace,
            invert: false,
            choices: choices(doc),
        }
    }

    fn title(&self) -> &'static str {
        match self {
            Self::Save { .. } => "Save selection",
            Self::Load { .. } => "Load selection",
        }
    }

    fn body(&mut self, ui: &mut Ui) {
        match self {
            Self::Save {
                target,
                op,
                choices,
            } => {
                let text = target
                    .and_then(|t| choices.iter().find(|c| c.0 == t))
                    .map_or("New channel", |c| c.1.as_str());
                crate::widgets::ComboBox::from_label("Into")
                    .selected_text(text)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(target, None, "New channel");
                        for (id, name) in choices.iter() {
                            ui.selectable_value(target, Some(*id), name);
                        }
                    });
                if target.is_some() {
                    op_combo(ui, op);
                }
            }
            Self::Load {
                id,
                op,
                invert,
                choices,
            } => {
                let text = choices
                    .iter()
                    .find(|c| c.0 == *id)
                    .map_or("", |c| c.1.as_str());
                crate::widgets::ComboBox::from_label("Channel")
                    .selected_text(text)
                    .show_ui(ui, |ui| {
                        for (cid, name) in choices.iter() {
                            ui.selectable_value(id, *cid, name);
                        }
                    });
                op_combo(ui, op);
                ui.checkbox(invert, "Invert");
            }
        }
    }

    fn apply(&self, app: &mut PhotogonApp) {
        let Some(tab) = app.tab_mut() else {
            return;
        };
        match self {
            Self::Save { target, op, .. } => {
                match tab.edit("Save Selection", |doc| doc.save_selection(*target, *op)) {
                    Some(id) => tab.channel = Some(id),
                    None => app.status = "Make a selection first.".into(),
                }
            }
            Self::Load { id, op, invert, .. } => {
                tab.edit("Load Selection", |doc| {
                    doc.load_selection(*id, *op, *invert)
                });
            }
        }
    }
}

pub fn show(app: &mut PhotogonApp, ctx: &Context, dialog: &mut SelectionDialog) -> Outcome {
    match frame(ctx, dialog.title(), "OK", |ui| dialog.body(ui)) {
        Some(true) => {
            dialog.apply(app);
            Outcome::Close
        }
        Some(false) => Outcome::Close,
        None => Outcome::Keep,
    }
}
