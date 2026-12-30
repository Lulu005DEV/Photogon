//! When the pictures hold more memory than Preferences > Performance allows,
//! tiles that are not needed now go to the scratch disk: the history first,
//! then the pictures of other tabs. They come back by themselves when they
//! are read.

use std::path::PathBuf;
use std::sync::OnceLock;

use egui::Context;
use photogon_core::rest::{self, Keep, Round};
use serde::{Deserialize, Serialize};

use crate::app::PhotogonApp;
use crate::session::Tab;

/// How much one frame may move. A disk writes this in a few hundredths of a
/// second.
const STEP: usize = 32 << 20;
/// How long to leave it when there was nothing left to move, in seconds.
const PAUSE: f64 = 4.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryPrefs {
    /// How much of the computer's memory pictures may take, in percent.
    pub percent: u8,
    /// The folder of the scratch disk; `None` is the system's own folder for
    /// such files.
    pub scratch: Option<PathBuf>,
}

impl Default for MemoryPrefs {
    fn default() -> Self {
        Self {
            percent: 70,
            scratch: None,
        }
    }
}

/// The computer's memory in bytes, or 8 GB where it does not say.
pub fn installed() -> u64 {
    static ALL: OnceLock<u64> = OnceLock::new();
    *ALL.get_or_init(|| {
        use sysinfo::{MemoryRefreshKind, RefreshKind, System};
        let wanted = RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram());
        let system = System::new_with_specifics(wanted).ok();
        let all = system.map_or(0, |s| s.total_memory());
        if all == 0 { 8 << 30 } else { all }
    })
}

impl MemoryPrefs {
    pub fn sanitised(mut self) -> Self {
        self.percent = self.percent.clamp(10, 95);
        self
    }

    /// How much memory pictures may take, in bytes.
    pub fn limit(&self) -> u64 {
        installed() / 100 * u64::from(self.percent)
    }

    pub fn folder(&self) -> PathBuf {
        self.scratch.clone().unwrap_or_else(std::env::temp_dir)
    }
}

/// What the check knows from one frame to the next.
#[derive(Default)]
pub struct Resting {
    /// A limit in bytes instead of the one in Preferences; for tests.
    pub limit: Option<usize>,
    /// The folder that was opened last, whether or not it could be used.
    opened: Option<PathBuf>,
    /// Not before this time.
    wait: f64,
    /// It was said that the disk is full.
    told: bool,
}

fn whole(tab: &mut Tab, round: &mut Round) {
    tab.doc.rest(round);
    tab.last_selection.iter_mut().for_each(|p| round.plane(p));
    past(tab, round);
}

/// What a tab only needs to go back.
fn past(tab: &mut Tab, round: &mut Round) {
    tab.history.rest(round);
    tab.opened.rest(round);
    for s in &mut tab.snapshots {
        s.doc.rest(round);
    }
}

/// One round over all tabs. `None` without a scratch disk.
fn round(tabs: &mut [Tab], front: usize, bytes: usize) -> Option<Result<usize, usize>> {
    let mut keep = Keep::default();
    let shown = |i: usize, t: &Tab| i == front || t.detached;
    for (i, tab) in tabs.iter().enumerate() {
        if shown(i, tab) {
            tab.doc.keep(&mut keep);
        }
    }
    let mut round = Round::new(&keep, bytes)?;
    // The past of every tab first. Where a tile is also in a picture that is
    // left alone, it stays.
    for tab in tabs.iter_mut() {
        past(tab, &mut round);
    }
    for (i, tab) in tabs.iter_mut().enumerate() {
        if !shown(i, tab) {
            whole(tab, &mut round);
        }
    }
    Some(round.end())
}

impl PhotogonApp {
    /// Called in every frame; does something only when memory is short and
    /// the mouse button is up.
    pub(crate) fn mind_memory(&mut self, ctx: &Context) {
        if rest::lost_something() {
            self.notice(
                "Part of a picture could not be read back from the scratch disk. Look the \
                 picture over before you save it.",
            );
        }
        let own = usize::try_from(self.settings.memory.limit()).unwrap_or(usize::MAX);
        let limit = self.resting.limit.unwrap_or(own);
        let (now, down) = ctx.input(|i| (i.time, i.pointer.any_down()));
        if rest::in_memory() <= limit || down || now < self.resting.wait {
            return;
        }
        self.follow_scratch_folder();
        match round(&mut self.tabs, self.current, STEP) {
            Some(Ok(moved)) if moved > 0 => ctx.request_repaint(),
            Some(Err(_)) => {
                self.resting.wait = now + PAUSE * 5.0;
                if !std::mem::replace(&mut self.resting.told, true) {
                    self.notice(
                        "The scratch disk is full. Choose another one in Preferences > \
                         Performance, or close some pictures.",
                    );
                }
            }
            _ => self.resting.wait = now + PAUSE,
        }
    }

    /// Opens the scratch disk the first time it is needed, and when another
    /// folder was chosen.
    pub(crate) fn follow_scratch_folder(&mut self) {
        let folder = self.settings.memory.folder();
        if self.resting.opened.as_ref() == Some(&folder) {
            return;
        }
        self.resting.told = false;
        self.resting.wait = 0.0;
        if rest::open(&folder).is_err() {
            let own = std::env::temp_dir();
            if folder == own || rest::open(&own).is_err() {
                rest::close();
            }
            self.notice(format!(
                "{} cannot be used as the scratch disk.",
                folder.display()
            ));
        }
        self.resting.opened = Some(folder);
    }
}
