//! Colour management commands: profiles and soft proofing.

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{Dialog, ProfileDialog, ProfileKind};

impl PhotogonApp {
    pub(super) fn run_colour_command(&mut self, command: Command) {
        let kind = match command {
            Command::AssignProfile => ProfileKind::Assign,
            Command::ConvertProfile => ProfileKind::Convert,
            Command::ProofColours | Command::GamutWarning => {
                self.toggle_proof(command);
                return;
            }
            _ => return,
        };
        let Some(tab) = self.tab() else {
            return;
        };
        let dialog = ProfileDialog::new(kind, &tab.doc);
        self.dialog = Some(Dialog::Profile(Box::new(dialog)));
    }

    fn toggle_proof(&mut self, command: Command) {
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let (flag, name) = match command {
            Command::ProofColours => (&mut tab.proof.proof_colours, "Proof colors"),
            _ => (&mut tab.proof.gamut_warning, "Gamut warning"),
        };
        *flag = !*flag;
        let state = if *flag { "on" } else { "off" };
        let proof = &tab.proof.proof;
        self.status = match proof.eyes {
            Some(_) if command == Command::ProofColours => format!("{name} {state}"),
            _ => {
                let device = proof.profile.description();
                format!("{name} {state} (proof device: {device}; screen assumed sRGB)")
            }
        };
    }
}
