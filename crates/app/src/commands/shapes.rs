//! Shape commands: combining shape layers and keeping a drawing as a
//! custom shape.

use photogon_core::doc::{CombineOp, LayerKind};
use photogon_core::vector::combine::merge_below;

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::NameFor;
use crate::tools::path_actions;

/// The active layer is an unlocked shape layer with another one under it.
fn can_combine(app: &PhotogonApp) -> bool {
    let Some(tab) = app.tab() else {
        return false;
    };
    let Some(active) = tab.doc.active_layer() else {
        return false;
    };
    let siblings = tab.doc.siblings(tab.doc.parent_of(active.id));
    let below = siblings
        .iter()
        .position(|&s| s == active.id)
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| tab.doc.layer(siblings[i]));
    let shape = |l: &photogon_core::Layer| {
        matches!(l.props.kind, LayerKind::Shape(_)) && !l.props.locks.pixels
    };
    shape(active) && below.is_some_and(shape)
}

pub fn enabled(command: Command, app: &PhotogonApp) -> bool {
    match command {
        Command::DefineCustomShape => app
            .tab()
            .and_then(|t| app.tools.pen.current(t))
            .is_some_and(|p| !p.is_empty()),
        _ => can_combine(app),
    }
}

impl PhotogonApp {
    pub(super) fn run_shape_command(&mut self, command: Command) {
        let op = match command {
            Command::ShapeAdd => CombineOp::Add,
            Command::ShapeSubtract => CombineOp::Subtract,
            Command::ShapeIntersect => CombineOp::Intersect,
            Command::ShapeExclude => CombineOp::Exclude,
            _ => return self.define_custom_shape(),
        };
        let label = match op {
            CombineOp::Add => "Combine Shapes",
            CombineOp::Subtract => "Subtract Front Shape",
            CombineOp::Intersect => "Intersect Shape Areas",
            CombineOp::Exclude => "Exclude Overlapping Shapes",
        };
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let id = tab.doc.active;
        tab.edit(label, |doc| {
            id.and_then(|id| merge_below(doc, id, op)).is_some()
        });
    }

    /// Asks what the current path is called as a custom shape.
    fn define_custom_shape(&mut self) {
        let Some(path) = path_actions::current(self) else {
            return;
        };
        let free = |n: &String| self.shapes.find(n).is_none();
        let name = if path.work || path.name.is_empty() {
            (1..).map(|n| format!("Shape {n}")).find(free)
        } else {
            Some(path.name)
        };
        self.ask_name(NameFor::Shape, &name.unwrap_or_default());
    }

    pub fn keep_custom_shape(&mut self, name: &str) {
        let Some(path) = path_actions::current(self) else {
            return;
        };
        let Some(name) = self.shapes.define(name, &path) else {
            self.status = "That path has no outline to keep.".into();
            return;
        };
        self.tools.options.shape.custom = name.clone();
        self.status = match self.shapes.write() {
            Some(note) => note,
            None => format!("Saved “{name}”. Pick it with the Custom Shape tool."),
        };
    }
}
