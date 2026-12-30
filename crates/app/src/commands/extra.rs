//! Commands that open a dialog, or work on files and tabs rather than pixels.

use egui::Context;

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, NewLayer, Palette, Preferences};
use crate::files::FileRequest;

pub fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let tab = app.tab();
    match command {
        C::CommandSearch
        | C::Preferences
        | C::ImportBrushes
        | C::ImportPresets
        | C::NewPatternTile => true,
        C::DefineBrushTip | C::AddPattern => tab.is_some(),
        C::ExportBrushes => !app.brushes.to_export().is_empty(),
        C::ExportSlices => tab.is_some_and(|t| !t.doc.extras.marks.slices.is_empty()),
        C::NewLayerDialog
        | C::SaveCopy
        | C::PlaceFile
        | C::NewSnapshot
        | C::CloseAll
        | C::QuickExport => tab.is_some(),
        // Reverting needs a file to go back to, and something to lose.
        C::Revert => tab.is_some_and(|t| t.source.is_some() && t.modified()),
        C::CloseOthers | C::NextDocument | C::PreviousDocument => app.tabs.len() > 1,
        C::MoveTabLeft => app.current > 0,
        C::MoveTabRight => app.current + 1 < app.tabs.len(),
        _ => false,
    }
}

impl PhotogonApp {
    pub(super) fn run_extra_command(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        let current = self.tab().map(|t| t.id);
        match command {
            C::CommandSearch => self.dialog = Some(Dialog::Palette(Palette::default())),
            C::Preferences => self.dialog = Some(Dialog::Preferences(Preferences::default())),
            C::NewLayerDialog => self.dialog = Some(Dialog::NewLayer(NewLayer::for_app(self))),
            C::Revert => {
                if let Some(id) = current {
                    self.revert_tab(ctx, id);
                }
            }
            C::SaveCopy => {
                self.requests
                    .extend(current.map(|tab| FileRequest::SaveCopy { tab }));
            }
            C::PlaceFile => self.requests.push(FileRequest::Place { linked: false }),
            C::QuickExport => {
                self.requests
                    .extend(current.map(|tab| FileRequest::QuickExport { tab }));
            }
            C::ExportSlices => {
                self.requests
                    .extend(current.map(|tab| FileRequest::ExportSlices { tab }));
            }
            C::CloseOthers => {
                self.closing = self
                    .tabs
                    .iter()
                    .map(|t| t.id)
                    .filter(|&id| Some(id) != current)
                    .collect();
            }
            C::CloseAll => self.closing = self.tabs.iter().map(|t| t.id).collect(),
            C::NextDocument | C::PreviousDocument => {
                let (count, next) = (self.tabs.len(), command == C::NextDocument);
                let by = if next { 1 } else { count.saturating_sub(1) };
                self.switch_to((self.current + by) % count.max(1));
            }
            C::MoveTabLeft => self.move_tab(self.current, self.current.saturating_sub(1)),
            C::MoveTabRight => self.move_tab(self.current, self.current + 1),
            C::NewSnapshot => self.take_snapshot(),
            C::DefineBrushTip => self.define_brush_tip(),
            C::AddPattern => self.add_pattern_to_library(),
            C::NewPatternTile => self.new_pattern_tile(),
            C::ImportBrushes => self.requests.push(FileRequest::ImportBrushes),
            C::ImportPresets => self.requests.push(FileRequest::ImportPresets),
            C::ExportBrushes => {
                let names = self.brushes.to_export();
                self.requests.push(FileRequest::ExportBrushes(names));
            }
            _ => {}
        }
    }

    /// Closes the next tab waiting to be closed, once nothing else is open. A
    /// tab with unsaved changes asks first, and Cancel stops the whole queue.
    pub(crate) fn process_closing(&mut self) {
        if self.closing.is_empty() || self.dialog.is_some() || !self.requests.is_empty() {
            return;
        }
        if self.jobs.is_busy() {
            return;
        }
        let id = self.closing.remove(0);
        if let Some(index) = self.tabs.iter().position(|t| t.id == id) {
            self.switch_to(index);
            self.request_close(index);
        }
    }

    /// Moves a tab; the same document stays current.
    pub fn move_tab(&mut self, from: usize, to: usize) {
        let count = self.tabs.len();
        if from >= count || to >= count || from == to {
            return;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.current = match self.current {
            c if c == from => to,
            c if from < c && c <= to => c - 1,
            c if to <= c && c < from => c + 1,
            c => c,
        };
    }

    /// Keeps the document as it is now under a name in the History panel.
    pub fn take_snapshot(&mut self) {
        if let Some(tab) = self.tab_mut() {
            tab.add_snapshot();
        }
    }
}
