//! Actions, batches, scripts and variables, on the window side. The work
//! itself is in `photogon_core::automate`; this is recording what the person
//! does, and the dialogs that start the rest.

pub mod cli;
pub mod droplet;
mod play;
mod record;
mod record_effect;

pub use record::Recording;

/// What the Actions panel and the recorder remember between frames.
#[derive(Default)]
pub struct Automation {
    pub recording: Option<Recording>,
    /// The action chosen in the panel.
    pub selected: Option<usize>,
    /// The name typed for a new action or a rename.
    pub name: String,
    /// The last script run, so a script that failed can be fixed and run again.
    pub script: String,
    /// What the Actions panel is searched for.
    pub search: String,
    pub samples: crate::panels::action_tiles::Samples,
}
