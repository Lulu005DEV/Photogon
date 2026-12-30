//! Remembering what went wrong in this run, and the last thing before the
//! program broke down in an earlier one.

use std::fmt::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use log::{Level, Log, Metadata, Record};

use super::plain;

/// Problems kept; older ones make room.
const MOST: usize = 40;

struct Note {
    at: Duration,
    text: String,
    times: usize,
}

static NOTES: Mutex<Vec<Note>> = Mutex::new(Vec::new());
static START: OnceLock<Instant> = OnceLock::new();
/// The file for the last words of a run that breaks down.
static LAST: OnceLock<PathBuf> = OnceLock::new();

pub(super) fn running() -> Duration {
    START.get_or_init(Instant::now).elapsed()
}

pub(super) fn clock(at: Duration) -> String {
    let s = at.as_secs();
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// Notes a problem, without the names in it.
pub fn remember(text: &str) {
    keep(plain(text));
}

fn keep(text: String) {
    let at = running();
    let mut notes = NOTES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(same) = notes.iter_mut().find(|n| n.text == text) {
        (same.at, same.times) = (at, same.times + 1);
        return;
    }
    if notes.len() == MOST {
        notes.remove(0);
    }
    let times = 1;
    notes.push(Note { at, text, times });
}

/// The notes, a line for each.
pub(super) fn list() -> String {
    let notes = NOTES.lock().unwrap_or_else(PoisonError::into_inner);
    let mut out = String::new();
    for n in notes.iter() {
        let times = if n.times > 1 {
            format!(" ({} times, last)", n.times)
        } else {
            String::new()
        };
        // Writing to a string cannot fail.
        let _ = writeln!(out, "  {}{times}  {}", clock(n.at), n.text);
    }
    out
}

/// What an earlier run left behind when it broke down.
pub(super) fn earlier() -> Option<String> {
    let text = std::fs::read_to_string(LAST.get()?).ok()?;
    Some(text.trim().to_owned()).filter(|t| !t.is_empty())
}

/// Passes everything on to the usual log, and keeps warnings and errors.
struct Ears(env_logger::Logger);

impl Log for Ears {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= Level::Warn || self.0.enabled(metadata)
    }

    fn log(&self, record: &Record) {
        if record.level() <= Level::Warn {
            let from = record.target().split("::").next().unwrap_or_default();
            remember(&format!("{from}, {}", record.args()));
        }
        self.0.log(record);
    }

    fn flush(&self) {
        self.0.flush();
    }
}

/// Where in the program it broke, and why, without names of files.
fn broke(info: &std::panic::PanicHookInfo) -> String {
    let payload = info.payload();
    let said = payload.downcast_ref::<String>().map(String::as_str);
    let said = said.or_else(|| payload.downcast_ref::<&str>().copied());
    // The program's own source, not a file of the person's.
    let place = info.location().map_or_else(String::new, |l| {
        let file = l.file().replace('\\', "/");
        let own = file.find("crates/").map_or("elsewhere", |at| &file[at..]);
        format!("{own}, line {}", l.line())
    });
    format!(
        "Broke at {place}: {}",
        plain(said.unwrap_or("no reason given"))
    )
}

/// Starts listening. `folder` is where the settings are.
pub fn listen(folder: Option<PathBuf>) {
    running();
    if let Some(folder) = folder {
        let _ = LAST.set(folder.join("last-problem.txt"));
    }
    let usual = env_logger::Builder::from_default_env().build();
    let most = usual.filter().max(log::LevelFilter::Warn);
    if log::set_boxed_logger(Box::new(Ears(usual))).is_ok() {
        log::set_max_level(most);
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let text = broke(info);
        // A file that cannot be written must not stop the usual message.
        if let Some(path) = LAST.get() {
            let version = env!("CARGO_PKG_VERSION");
            let _ = std::fs::write(path, format!("Photogon {version}. {text}\n"));
        }
        keep(text);
        before(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_problem_twice_is_one_line() {
        remember("The one thing: went wrong");
        remember("The one thing: went wrong");
        let list = list();
        let lines: Vec<&str> = list
            .lines()
            .filter(|l| l.contains("The one thing"))
            .collect();
        assert_eq!(lines.len(), 1, "{list}");
        assert!(lines[0].contains("(2 times, last)"), "{list}");
    }

    #[test]
    fn time_is_told_in_hours_minutes_and_seconds() {
        assert_eq!(clock(Duration::from_secs(3 * 3600 + 5 * 60 + 9)), "3:05:09");
    }
}
