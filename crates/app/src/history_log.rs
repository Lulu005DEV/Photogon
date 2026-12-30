//! The history log: a text file that says which pictures were opened and,
//! if asked, what was done to them. Off until Preferences turns it on.

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::app::PhotogonApp;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Detail {
    #[default]
    Off,
    /// Pictures opened and closed.
    Sessions,
    /// That, and every step in the History panel.
    Concise,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogPrefs {
    pub detail: Detail,
    /// The file to write; `history-log.txt` in the settings folder if unset.
    pub file: Option<PathBuf>,
}

/// What the log has already said about each open picture.
#[derive(Default)]
pub struct HistoryLog {
    seen: HashMap<u64, Seen>,
}

struct Seen {
    name: String,
    steps: usize,
    state: u64,
}

/// "2026-12-21 22:10:03" for a moment, in UTC.
fn stamp(seconds: u64) -> String {
    let (days, rest) = ((seconds / 86_400) as i64, seconds % 86_400);
    // Days since 1970 to a date, counting years from 1 March.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let (h, m, s) = (rest / 3600, rest / 60 % 60, rest % 60);
    format!("{year:04}-{month:02}-{day:02} {h:02}:{m:02}:{s:02}")
}

impl PhotogonApp {
    /// The file the log goes to, if there is anywhere to put it.
    pub fn history_log_file(&self) -> Option<PathBuf> {
        let chosen = self.settings.history_log.file.clone();
        let own = self
            .config
            .as_ref()
            .map(|c| c.dir().join("history-log.txt"));
        chosen.or(own)
    }

    /// Writes what has happened since the last frame.
    pub(crate) fn keep_history_log(&mut self) {
        let detail = self.settings.history_log.detail;
        if detail == Detail::Off {
            self.workspace.history_log.seen.clear();
            return;
        }
        let mut lines = Vec::new();
        let known = &mut self.workspace.history_log.seen;
        for tab in &self.tabs {
            let (steps, state) = (tab.history.applied(), tab.history.state());
            let seen = known.entry(tab.id).or_insert_with(|| {
                lines.push(format!("{}\topened", tab.name));
                Seen {
                    name: tab.name.clone(),
                    steps,
                    state,
                }
            });
            if detail == Detail::Concise && seen.state != state {
                if steps > seen.steps {
                    let new = tab.history.labels().take(steps).skip(seen.steps);
                    lines.extend(new.map(|l| format!("{}\t{l}", tab.name)));
                } else if steps < seen.steps {
                    lines.push(format!("{}\twent back to step {steps}", tab.name));
                } else if let Some(l) = tab.history.last_label() {
                    // The oldest step was dropped, or one replaced another.
                    lines.push(format!("{}\t{l}", tab.name));
                }
            }
            (seen.steps, seen.state) = (steps, state);
            seen.name.clone_from(&tab.name);
        }
        let open: Vec<u64> = self.tabs.iter().map(|t| t.id).collect();
        known.retain(|id, seen| {
            let here = open.contains(id);
            if !here {
                lines.push(format!("{}\tclosed", seen.name));
            }
            here
        });
        if lines.is_empty() {
            return;
        }
        let Some(file) = self.history_log_file() else {
            return;
        };
        if let Err(e) = append(&file, &lines) {
            self.settings.history_log.detail = Detail::Off;
            self.status = format!("The history log could not be written and is now off: {e}");
        }
    }
}

fn append(file: &std::path::Path, lines: &[String]) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let when = stamp(now);
    let text: String = lines.iter().map(|l| format!("{when} UTC\t{l}\n")).collect();
    out.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::stamp;

    #[test]
    fn moments_become_dates() {
        assert_eq!(stamp(0), "1970-01-01 00:00:00");
        assert_eq!(stamp(951_782_400), "2000-02-29 00:00:00");
        assert_eq!(stamp(1_798_754_399), "2026-12-31 21:59:59");
        assert_eq!(stamp(1_735_689_599), "2024-12-31 23:59:59");
    }
}
