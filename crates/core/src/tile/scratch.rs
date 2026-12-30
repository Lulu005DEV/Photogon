//! The scratch disk: a file that takes tiles memory has no room for. It is
//! gone when the program ends, and what a crash left behind goes at the next
//! start.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use super::Texel;

const NAME: &str = "photogon-scratch-";
const ENDING: &str = ".tmp";

#[derive(Debug, Default)]
struct Room {
    end: u64,
    /// Places that are free again, by their length.
    free: HashMap<usize, Vec<u64>>,
}

#[derive(Debug)]
pub struct Scratch {
    file: Mutex<File>,
    room: Mutex<Room>,
    path: PathBuf,
    used: AtomicU64,
}

/// Where a tile is in the file. Its room is free again once nobody needs it.
#[derive(Debug)]
pub(super) struct Place {
    scratch: Arc<Scratch>,
    at: u64,
    len: usize,
}

static CURRENT: RwLock<Option<Arc<Scratch>>> = RwLock::new(None);
/// A tile could not be read back.
static LOST: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(windows)]
fn own(options: &mut OpenOptions) {
    use std::os::windows::fs::OpenOptionsExt;
    /// FILE_FLAG_DELETE_ON_CLOSE: Windows removes the file, even after a crash.
    const DELETE_ON_CLOSE: u32 = 0x0400_0000;
    options.custom_flags(DELETE_ON_CLOSE);
}

#[cfg(not(windows))]
fn own(_: &mut OpenOptions) {}

/// Elsewhere a file that is open can lose its name at once: nobody else sees
/// it, and the system frees its room however the program ends.
#[cfg(not(windows))]
fn unname(path: &Path) {
    let _ = std::fs::remove_file(path);
}

#[cfg(windows)]
fn unname(_: &Path) {}

/// Removes the files of runs that ended badly. Those of a program that is
/// still running cannot be removed on Windows, and elsewhere stay usable.
fn sweep_up(folder: &Path) {
    let Ok(all) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in all.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(NAME) && name.ends_with(ENDING) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Makes `folder` the scratch disk for all tiles that go to rest from now on.
/// Those that rest already stay where they are.
pub fn open(folder: &Path) -> io::Result<()> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    sweep_up(folder);
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    let path = folder.join(format!("{NAME}{}-{number}{ENDING}", std::process::id()));
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(true);
    own(&mut options);
    let file = options.open(&path)?;
    unname(&path);
    let scratch = Scratch {
        file: Mutex::new(file),
        room: Mutex::default(),
        path,
        used: AtomicU64::new(0),
    };
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(scratch));
    Ok(())
}

/// No more tiles go to rest.
pub fn close() {
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = None;
}

pub(super) fn current() -> Option<Arc<Scratch>> {
    CURRENT
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Bytes on the scratch disk now.
pub fn in_use() -> u64 {
    current().map_or(0, |s| s.used.load(Ordering::Relaxed))
}

/// True once after a tile could not be read back from the disk.
pub fn lost_something() -> bool {
    LOST.swap(false, Ordering::Relaxed)
}

impl Scratch {
    pub(super) fn write<P: Texel>(self: &Arc<Self>, pixels: &[P]) -> io::Result<Place> {
        let bytes: &[u8] = bytemuck::cast_slice(pixels);
        let len = bytes.len();
        let at = {
            let mut room = lock(&self.room);
            let again = room.free.get_mut(&len).and_then(Vec::pop);
            again.unwrap_or_else(|| {
                let at = room.end;
                room.end += len as u64;
                at
            })
        };
        // The place exists from here on, so its room is free again on failure.
        self.used.fetch_add(len as u64, Ordering::Relaxed);
        let place = Place {
            scratch: self.clone(),
            at,
            len,
        };
        let mut file = lock(&self.file);
        file.seek(SeekFrom::Start(at))?;
        file.write_all(bytes)?;
        drop(file);
        Ok(place)
    }
}

impl Place {
    /// The pixels. If the disk fails them they are empty, and the program is
    /// told; there is no other copy.
    pub(super) fn read<P: Texel>(&self, count: usize) -> Vec<P> {
        let mut pixels = vec![P::default(); count];
        let bytes: &mut [u8] = bytemuck::cast_slice_mut(&mut pixels);
        let mut file = lock(&self.scratch.file);
        let read = file
            .seek(SeekFrom::Start(self.at))
            .and_then(|_| file.read_exact(bytes));
        if read.is_err() {
            LOST.store(true, Ordering::Relaxed);
        }
        pixels
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut room = lock(&self.scratch.room);
        room.free.entry(self.len).or_default().push(self.at);
        let len = self.len as u64;
        self.scratch.used.fetch_sub(len, Ordering::Relaxed);
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // On Windows it goes by itself when it is closed.
        let _ = std::fs::remove_file(&self.path);
    }
}
