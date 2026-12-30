//! The dialogs of File > Automate that make new pictures from files.

mod fit;
mod merge;
mod pages;

pub use fit::FitDialog;
pub use merge::{HdrFiles, MergeDialog};
pub use pages::{SheetDialog, SlidesDialog};

pub(super) use fit::show as fit;
pub(super) use merge::{hdr, photomerge};
pub(super) use pages::{sheet, slides};
