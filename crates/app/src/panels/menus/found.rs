//! Commands that only a panel's menu has, under names of their own, so that
//! the command search finds them too.

use crate::app::PhotogonApp;
use crate::dialogs::NameFor;
use crate::panels::{comps as comps_panel, paths as paths_panel};
use crate::tools::path_actions as actions;
use crate::tools::pen_view::{self, Action};

/// What the menus of the Paths and Layer Comps panels do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelItem {
    NewPath,
    DuplicatePath,
    DeletePath,
    MakeWorkPath,
    MakeSelection,
    FillPath,
    StrokePath,
    MakeVectorMask,
    MakeShapeLayer,
    NewComp,
    NextComp,
    PreviousComp,
}

impl PanelItem {
    pub const ALL: [Self; 12] = [
        Self::NewPath,
        Self::DuplicatePath,
        Self::DeletePath,
        Self::MakeWorkPath,
        Self::MakeSelection,
        Self::FillPath,
        Self::StrokePath,
        Self::MakeVectorMask,
        Self::MakeShapeLayer,
        Self::NewComp,
        Self::NextComp,
        Self::PreviousComp,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::NewPath => "New Path",
            Self::DuplicatePath => "Duplicate Path",
            Self::DeletePath => "Delete Path",
            Self::MakeWorkPath => "Make Work Path…",
            Self::MakeSelection => "Make Selection…",
            Self::FillPath => "Fill Path",
            Self::StrokePath => "Stroke Path…",
            Self::MakeVectorMask => "Make Vector Mask",
            Self::MakeShapeLayer => "Make Shape Layer",
            Self::NewComp => "New Layer Comp…",
            Self::NextComp => "Apply Next Layer Comp",
            Self::PreviousComp => "Apply Previous Layer Comp",
        }
    }

    /// The panel whose menu has it.
    pub fn panel(self) -> &'static str {
        match self {
            Self::NewComp | Self::NextComp | Self::PreviousComp => "Layer Comps panel",
            _ => "Paths panel",
        }
    }

    pub fn enabled(self, app: &PhotogonApp) -> bool {
        let Some(tab) = app.tab() else {
            return false;
        };
        match self {
            Self::NewPath | Self::NewComp => true,
            Self::DuplicatePath | Self::DeletePath => app.tools.pen.current(tab).is_some(),
            Self::MakeWorkPath => tab.doc.selection.is_some(),
            Self::NextComp | Self::PreviousComp => !tab.doc.extras.comps.is_empty(),
            _ => actions::current(app).is_some(),
        }
    }

    pub fn run(self, app: &mut PhotogonApp) {
        match self {
            Self::NewPath => actions::add(app),
            Self::DuplicatePath => actions::duplicate(app),
            Self::DeletePath => actions::delete(app),
            Self::MakeWorkPath => paths_panel::ask_work_path(app),
            Self::MakeSelection => paths_panel::ask_selection(app),
            Self::FillPath => actions::fill(app),
            Self::StrokePath => paths_panel::ask_stroke(app),
            Self::MakeVectorMask | Self::MakeShapeLayer => {
                let mask = self == Self::MakeVectorMask;
                let action = if mask { Action::Mask } else { Action::Shape };
                if let Some(path) = actions::current(app) {
                    pen_view::run(app, action, path);
                }
            }
            Self::NewComp => {
                let name = comps_panel::next_name(app);
                app.ask_name(NameFor::Comp, &name);
            }
            Self::NextComp => comps_panel::step(app, 1),
            Self::PreviousComp => comps_panel::step(app, -1),
        }
    }
}
