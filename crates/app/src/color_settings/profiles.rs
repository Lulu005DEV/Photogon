//! The profiles to choose from: Photogon's own and those installed on this
//! computer.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use photogon_core::cms::Profile;

use super::Pick;

#[derive(Clone, Debug)]
pub struct Listed {
    pub name: String,
    pub profile: Profile,
    pub from: Pick,
}

/// Where the system keeps profiles.
fn folders() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(windows) = std::env::var_os("SystemRoot") {
        out.push(PathBuf::from(windows).join("System32/spool/drivers/color"));
    }
    if cfg!(target_os = "macos") {
        out.push("/System/Library/ColorSync/Profiles".into());
        out.push("/Library/ColorSync/Profiles".into());
        if let Some(home) = std::env::var_os("HOME") {
            out.push(PathBuf::from(home).join("Library/ColorSync/Profiles"));
        }
    }
    if cfg!(target_os = "linux") {
        out.push("/usr/share/color/icc".into());
        if let Some(home) = std::env::var_os("HOME") {
            out.push(PathBuf::from(home).join(".local/share/icc"));
        }
    }
    out
}

/// Files that are far too large for a profile are left alone.
const LARGEST: u64 = 32 << 20;
/// A folder with more than this is not read to its end.
const MOST: usize = 400;

fn collect(folder: &Path, deep: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if out.len() >= MOST {
            return;
        }
        if path.is_dir() {
            if deep > 0 {
                collect(&path, deep - 1, out);
            }
            continue;
        }
        let ending = path.extension().map(|e| e.to_string_lossy().to_lowercase());
        let small = entry.metadata().is_ok_and(|m| m.len() < LARGEST);
        if small && matches!(ending.as_deref(), Some("icc" | "icm")) {
            out.push(path);
        }
    }
}

fn installed() -> &'static [Listed] {
    static FOUND: OnceLock<Vec<Listed>> = OnceLock::new();
    FOUND.get_or_init(|| {
        let mut files = Vec::new();
        for folder in folders() {
            collect(&folder, 2, &mut files);
        }
        let read = |path: PathBuf| {
            let profile = Profile::parse(&std::fs::read(&path).ok()?).ok()?;
            let name = profile.description();
            (!name.is_empty()).then_some(Listed {
                name,
                profile,
                from: Pick::File(path),
            })
        };
        let mut found: Vec<Listed> = files.into_iter().filter_map(read).collect();
        found.sort_by_key(|l| l.name.to_lowercase());
        found.dedup_by(|a, b| a.name == b.name);
        found
    })
}

/// Photogon's own first, then the installed ones it does not have.
pub fn all() -> Vec<Listed> {
    let own = Profile::built_in().into_iter().map(|profile| {
        let name = profile.description();
        Listed {
            from: Pick::BuiltIn(name.clone()),
            name,
            profile,
        }
    });
    let mut out: Vec<Listed> = own.collect();
    let more = installed()
        .iter()
        .filter(|l| !out.iter().any(|o| o.name == l.name));
    let more: Vec<_> = more.cloned().collect();
    out.extend(more);
    out
}
