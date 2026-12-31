//! Downloading a model, or a new version of Photogon. The transfer itself is done by `curl`, which is part
//! of Windows 10 and 11: it uses the certificates of Windows, picks up where
//! a broken download stopped, and needs no code of ours.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use crate::catalog::Part;
use crate::store::print_of;
use crate::{Error, Model, Store};

/// How far a download is. Shared between the download and who watches it.
#[derive(Debug, Default)]
pub struct Progress {
    done: AtomicU64,
    stop: AtomicBool,
}

impl Progress {
    /// Bytes that are here.
    pub fn done(&self) -> u64 {
        self.done.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// Why a download ended early.
#[derive(Debug, thiserror::Error)]
pub enum Failed {
    #[error("stopped")]
    Stopped,
    #[error("there is no connection to the internet, or the server does not answer")]
    NoConnection,
    #[error("the file is no longer at its address")]
    Gone,
    #[error("the connection broke off; try again to go on from there")]
    Broken,
    #[error("the file could not be written; is the disk full?")]
    Disk,
    #[error("curl, the part of Windows that downloads files, could not be started")]
    NoCurl,
    #[error("the download failed (curl error {0})")]
    Other(i32),
    #[error("what came is not the file its makers published, so it was deleted")]
    Wrong,
}

/// The copy that belongs to Windows, never one that lies in the way.
fn curl() -> PathBuf {
    match std::env::var_os("SystemRoot") {
        Some(root) if cfg!(windows) => Path::new(&root).join("System32").join("curl.exe"),
        _ => PathBuf::from("curl"),
    }
}

/// Photogon's own server for tests may answer without a certificate.
fn is_test(from: &str) -> bool {
    cfg!(debug_assertions) && from.starts_with("http://127.0.0.1:")
}

fn ask(from: &str) -> Command {
    let kinds = if is_test(from) { "=http" } else { "=https" };
    let mut command = Command::new(curl());
    command
        .args(["--fail", "--location", "--silent", "--show-error"])
        .args(["--proto", kinds, "--proto-redir", kinds])
        .args(["--connect-timeout", "30", "--retry", "2"])
        .stdin(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No black window.
        command.creation_flags(0x0800_0000);
    }
    command
}

fn start(from: &str, to: &Path) -> Result<Child, Failed> {
    let mut command = ask(from);
    command
        // A minute with next to nothing coming in is a broken line.
        .args(["--speed-limit", "1000", "--speed-time", "60"])
        .args(["--continue-at", "-", "--output"])
        .arg(to)
        .arg(from)
        .stdout(Stdio::null());
    command.spawn().map_err(|_| Failed::NoCurl)
}

/// A short text from a server that wants to know who asks for it.
pub fn text(from: &str, who: &str) -> Result<String, Failed> {
    let mut command = ask(from);
    command
        .args(["--max-time", "30", "--max-filesize", "4000000"])
        .args(["--user-agent", who])
        .arg(from);
    let out = command.output().map_err(|_| Failed::NoCurl)?;
    match out.status.success() {
        true => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        false => Err(meaning(out.status.code())),
    }
}

/// What the numbers that curl ends with mean.
fn meaning(code: Option<i32>) -> Failed {
    match code {
        Some(5..=7 | 28 | 35 | 60) => Failed::NoConnection,
        Some(22) => Failed::Gone,
        Some(18 | 52 | 55 | 56 | 92) => Failed::Broken,
        Some(23) => Failed::Disk,
        Some(n) => Failed::Other(n),
        None => Failed::Broken,
    }
}

fn length(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |m| m.len())
}

/// Brings a file of `size` bytes to `to`, going on where an earlier download
/// stopped. What it is still has to be checked.
fn bring(
    from: &str,
    to: &Path,
    size: u64,
    (before, progress): (u64, &Progress),
) -> Result<(), Failed> {
    if length(to) > size {
        fs::remove_file(to).map_err(|_| Failed::Disk)?;
    }
    if length(to) < size {
        let mut child = start(from, to)?;
        let end = loop {
            progress.done.store(before + length(to), Ordering::Relaxed);
            // Nothing can be larger than it should be.
            if progress.stopped() || length(to) > size {
                // It may have ended by itself in the meantime.
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => std::thread::sleep(Duration::from_millis(100)),
                Err(_) => return Err(Failed::Broken),
            }
        };
        match end {
            None if progress.stopped() => return Err(Failed::Stopped),
            None => {}
            Some(status) if status.success() => {}
            Some(status) => {
                let mut words = String::new();
                if let Some(e) = &mut child.stderr {
                    // Only for the log; the number says enough.
                    let _ = e.read_to_string(&mut words);
                }
                return Err(meaning(status.code()));
            }
        }
    }
    progress.done.store(before + size, Ordering::Relaxed);
    Ok(())
}

/// Downloads one file and checks its size and its fingerprint (SHA-256). What
/// is not the right file is deleted.
pub fn file(
    from: &str,
    to: &Path,
    (size, print): (u64, &str),
    progress: &Progress,
) -> Result<(), Failed> {
    bring(from, to, size, (0, progress))?;
    let own = print_of(to, &AtomicU64::new(0)).map_err(|_| Failed::Disk)?;
    if length(to) == size && own.eq_ignore_ascii_case(print) {
        return Ok(());
    }
    // If it cannot be deleted either, the next try starts with it again.
    let _ = fs::remove_file(to);
    Err(Failed::Wrong)
}

fn part(store: &Store, part: &Part, before: u64, progress: &Progress) -> Result<(), Failed> {
    let to = store.growing(part);
    bring(part.from, &to, part.size, (before, progress))?;
    store.accept(part).map_err(|e| match e {
        Error::Damaged => Failed::Wrong,
        _ => Failed::Disk,
    })
}

/// Downloads what is missing of a model and checks it. Stopping keeps what
/// has come so far for the next time.
pub fn model(store: &Store, model: Model, progress: &Progress) -> Result<(), Failed> {
    fs::create_dir_all(store.folder()).map_err(|_| Failed::Disk)?;
    let missing = store.missing(model);
    let mut before = model.size() - missing.iter().map(|p| p.size).sum::<u64>();
    for p in missing {
        part(store, p, before, progress)?;
        before += p.size;
    }
    Ok(())
}
