//! Things that run without a window: recorded steps, batches of files,
//! scripts and data-driven variables. The app's panels and dialogs sit on
//! top of this, and so do `--batch` and droplets.

mod action;
mod acts;
mod batch;
mod brushed;
mod changes;
mod csv;
mod data;
mod derive;
mod edits;
mod job;
mod packed;
mod report;
mod script;
mod script_fns;
mod sheet;
mod small;
mod step;

pub use crate::doc::{Bind, Binding, DataSet, Variables};
pub use action::{Action, ActionFile};
pub use acts::Act;
pub use batch::{collect, openable, run_batch, run_file};
pub use brushed::Brushed;
pub use changes::Change;
pub use csv::{Table, parse_csv};
pub use data::{apply_set, export_sets, import_table, set_text};
pub use derive::derive;
pub use edits::Edit;
pub use job::{Clash, Destination, Job, JobFile, Output, Target};
pub use packed::Packed;
pub use report::{FileReport, Report};
pub use script::{check_script, run_script};
pub use sheet::{Sheet, contact_sheet};
pub use step::{Fonts, Run, Step, readable};
