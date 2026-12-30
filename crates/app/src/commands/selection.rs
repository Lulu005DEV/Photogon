//! Select menu actions.

use photogon_core::select;

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{AmountDialog, AmountKind, Dialog};

impl PhotogonApp {
    pub(super) fn run_select_command(&mut self, command: Command) {
        use Command as C;
        let kind = match command {
            C::Feather => Some(AmountKind::Feather),
            C::Expand => Some(AmountKind::Expand),
            C::Contract => Some(AmountKind::Contract),
            _ => None,
        };
        if let Some(kind) = kind {
            self.dialog = Some(Dialog::Amount(AmountDialog::new(kind)));
            return;
        }
        let Some(tab) = self.tab_mut() else {
            return;
        };
        match command {
            C::SelectAll => {
                tab.edit("Select All", select::select_all);
            }
            C::Deselect => {
                tab.edit("Deselect", select::deselect);
            }
            C::InvertSelection => {
                tab.edit("Select Inverse", select::invert);
            }
            C::SelectOpaque => {
                tab.edit("Load Selection", select::from_layer_alpha);
            }
            _ => {}
        }
    }
}
