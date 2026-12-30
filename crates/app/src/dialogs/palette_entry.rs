//! What the command search can find.

use egui::Context;
use photogon_core::filter::fx::FxKind;

use crate::app::PhotogonApp;
use crate::commands::Command;
use crate::panels::PanelItem;
use crate::tools::Tool;
use crate::workspace::layout::PanelId;

/// The command's name, after the word "Select" where its menu says that:
/// people look for "Select Subject", and the menu has "Subject".
pub(super) fn full_name(c: Command) -> String {
    use Command as C;
    let select = matches!(
        c,
        C::SelectAll
            | C::InvertSelection
            | C::Expand
            | C::Contract
            | C::Feather
            | C::SelectGrow
            | C::SelectSimilar
            | C::SelectSmooth
            | C::SelectBorder
            | C::SelectSubject
            | C::SelectSky
    );
    let first = if select { "Select " } else { "" };
    // The menu of a linked smart object calls it by its other name.
    let last = match c {
        C::ReplaceContents => " (Relink to File)",
        C::Rasterize => " (Type, Shape, Smart Object)",
        _ => "",
    };
    format!("{first}{}{last}", c.label())
}

/// A row in the list: a command, a table-driven filter, or a tool, panel or
/// workspace (shown as "Tool: Move", "Panel: Navigator", "Workspace: Painting").
#[derive(Clone, PartialEq)]
pub(super) enum Entry {
    Command(Command),
    Filter(FxKind),
    Tool(Tool),
    Panel(PanelId),
    Workspace(String),
    /// Something in a panel's menu.
    Item(PanelItem),
}

impl Entry {
    /// The model that does this better.
    pub fn model(&self) -> Option<photogon_ai::Model> {
        match self {
            Self::Command(c) => crate::models::helps(*c),
            Self::Tool(t) => crate::models::helps_tool(*t),
            _ => None,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Command(c) => full_name(*c),
            // There is another Grain among the adjustments.
            Self::Filter(k) if k.spec().gallery => format!("{} (Filter Gallery)", k.spec().name),
            Self::Filter(k) => k.label().to_owned(),
            Self::Tool(t) => format!("Tool: {}", t.label()),
            Self::Panel(p) => format!("Panel: {}", p.title()),
            Self::Workspace(w) => format!("Workspace: {w}"),
            Self::Item(i) => format!("{} ({})", i.label(), i.panel()),
        }
    }

    pub fn run(self, app: &mut PhotogonApp, ctx: &Context) {
        match self {
            Self::Command(command) => app.run(ctx, command),
            Self::Filter(kind) => app.run_fx(ctx, kind),
            Self::Tool(tool) => app.tools.select(tool),
            Self::Panel(id) => {
                let screen = &mut app.workspace.screen;
                (screen.hide_all, screen.hide_panels) = (false, false);
                app.open_panel(id);
            }
            Self::Workspace(name) => {
                app.use_workspace(&name);
            }
            Self::Item(item) => item.run(app),
        }
    }
}
