//! Channel commands: alpha and spot channels, Apply Image, Calculations.

use photogon_core::Plane;
use photogon_core::doc::ChannelKind;
use photogon_core::mode::{Plate, plates_for};
use photogon_core::select::SelectOp;

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{
    ApplyDialog, CalcDialog, ChannelDialog, ChannelSource, CopyChannel, Dialog, SelectionDialog,
};

/// Which channel a command selects; `None` is how light the picture is.
pub(super) fn load_of(command: Command) -> Option<usize> {
    match command {
        Command::LoadChannel1 => Some(0),
        Command::LoadChannel2 => Some(1),
        Command::LoadChannel3 => Some(2),
        Command::LoadChannel4 => Some(3),
        _ => None,
    }
}

impl PhotogonApp {
    pub(super) fn load_plate(&mut self, command: Command) {
        let Some(tab) = self.tab() else { return };
        let plates = plates_for(&tab.doc.info.mode);
        let plate = load_of(command).and_then(|i| plates.get(i).copied());
        self.select_plate(plate, SelectOp::Replace);
    }

    /// A selection that is strong where the channel is light.
    pub(crate) fn select_plate(&mut self, plate: Option<Plate>, op: SelectOp) {
        if let Some(tab) = self.tab_mut() {
            tab.edit("Load Selection", |doc| {
                let plane = doc.plate_plane(plate);
                doc.select_values(&plane, op);
            });
        }
    }

    pub(super) fn run_channel_command(&mut self, command: Command) {
        use Command as C;
        let Some(tab) = self.tab_mut() else {
            return;
        };
        if command == C::ChannelDuplicate && tab.chosen_sheet().is_none() {
            let from = tab.proof.plate.map(ChannelSource::Plate);
            let from = from.or(tab.chosen_channel().map(ChannelSource::Saved));
            self.dialog = from.map(|f| Dialog::CopyChannel(CopyChannel::new(tab, f)));
            return;
        }
        let chosen = tab.chosen_channel();
        let sheet = tab.chosen_sheet();
        let dialog = match command {
            C::ChannelNewSpot => Dialog::Channel(ChannelDialog::spot()),
            C::ChannelOptions => match chosen
                .and_then(|id| ChannelDialog::options(&tab.doc, id))
                .or_else(|| ChannelDialog::sheet(&tab.doc, sheet?))
            {
                Some(d) => Dialog::Channel(d),
                None => return,
            },
            C::SaveSelection => Dialog::Selection(SelectionDialog::save(&tab.doc, chosen)),
            C::LoadSelection => match chosen.or(tab.doc.channels().first().map(|c| c.id)) {
                Some(id) => Dialog::Selection(SelectionDialog::load(&tab.doc, id)),
                None => return,
            },
            C::ApplyImage => Dialog::Apply(Box::new(ApplyDialog::new(&tab.doc))),
            C::Calculations => Dialog::Calc(Box::new(CalcDialog::new(&tab.doc))),
            _ => {
                direct(self, command);
                return;
            }
        };
        self.dialog = Some(dialog);
    }
}

/// The commands that act at once, without a dialog.
fn direct(app: &mut PhotogonApp, command: Command) {
    act(app, command);
    // A new channel is shown by itself, and one that was changed.
    if matches!(command, Command::ChannelNew | Command::ChannelInvert)
        && let Some(id) = app.tab().and_then(|t| t.chosen_channel())
    {
        app.enter_channel(id);
    }
}

fn act(app: &mut PhotogonApp, command: Command) {
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let chosen = tab.chosen_channel();
    if let Some(id) = tab.chosen_sheet()
        && command != Command::ChannelNew
    {
        tab.run_on_sheet(command, id);
        return;
    }
    match (command, chosen) {
        (Command::ChannelNew, _) => {
            let id = tab.edit("New Alpha Channel", |doc| {
                doc.add_channel(None, ChannelKind::Alpha, Plane::new(0))
            });
            tab.channel = Some(id);
        }
        (Command::ChannelDelete, Some(id)) => {
            tab.edit("Delete Channel", |doc| doc.remove_channel(id));
            tab.channel = None;
        }
        (Command::ChannelInvert, Some(id)) => {
            tab.edit("Invert Channel", |doc| doc.invert_channel(id));
        }
        _ => {}
    }
}

impl crate::session::Tab {
    /// Shows one colour channel of the picture by itself, counted from the
    /// first. Nothing happens if the picture has fewer.
    pub fn show_plate(&mut self, index: usize) {
        if crate::panels::sheets::has(&self.doc) {
            self.show_sheet(Some(index));
            return;
        }
        let plates = photogon_core::mode::plates_for(&self.doc.info.mode);
        if let Some(&plate) = plates.get(index) {
            self.proof.plate = Some(plate);
        }
    }
}
