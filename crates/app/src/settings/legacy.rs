//! Settings left by version 0.1.0, when the program was called Lamina.
//!
//! The first time Photogon starts and has no settings folder of its own, the
//! old folder is copied across (not moved, so the old one stays as a backup).
//! After that the two are independent.

use std::path::{Path, PathBuf};

/// The folder 0.1.0 used, found by the same rules as the current folder.
pub(super) fn old_dir(var: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    if let Some(appdata) = var("APPDATA") {
        Some(PathBuf::from(appdata).join("Lamina"))
    } else if let Some(xdg) = var("XDG_CONFIG_HOME") {
        Some(PathBuf::from(xdg).join("lamina"))
    } else {
        Some(PathBuf::from(var("HOME")?).join(".config").join("lamina"))
    }
}

/// Copies `old` to `new` when `new` does not exist yet and `old` does.
/// Returns whether anything was copied. The copy is made beside `new` and put
/// in place only when it is complete, so a failure leaves no half-copied
/// folder and the next start tries again. The old folder is never changed.
pub fn migrate(old: &Path, new: &Path) -> std::io::Result<bool> {
    if new.exists() || !old.is_dir() {
        return Ok(false);
    }
    let name = new
        .file_name()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "no folder name"))?;
    let mut staging_name = name.to_owned();
    staging_name.push(".copying");
    let staging = new.with_file_name(staging_name);
    let _ = std::fs::remove_dir_all(&staging);
    let done = copy_tree(old, &staging).and_then(|()| std::fs::rename(&staging, new));
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    done.map(|()| true)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
