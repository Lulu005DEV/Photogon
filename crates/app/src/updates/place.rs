//! Where this copy of Photogon is, and putting a new version in its place.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::release::Kind;

/// What there is to replace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// Installed by the setup program, which also replaces it.
    Windows,
    /// The path of Photogon.app.
    Mac(PathBuf),
    /// The path of the AppImage.
    AppImage(PathBuf),
}

impl Place {
    pub fn kind(&self) -> Kind {
        match self {
            Self::Windows => Kind::Setup,
            Self::Mac(_) => Kind::MacZip,
            Self::AppImage(_) => Kind::AppImage,
        }
    }

    /// `None` when this copy cannot replace itself: a package that the system
    /// looks after, a program that was built by hand, or a folder where
    /// nothing may be written.
    pub fn own() -> Option<Self> {
        let program = std::env::current_exe().ok()?;
        if cfg!(windows) {
            let there = program.with_file_name("uninstall.exe").is_file();
            return there.then_some(Self::Windows);
        }
        if cfg!(target_os = "macos") {
            return bundle_of(&program).filter(|b| may_write(b)).map(Self::Mac);
        }
        let image = PathBuf::from(std::env::var_os("APPIMAGE")?);
        // The image is mounted while it runs, and this program is in it.
        let mounted = PathBuf::from(std::env::var_os("APPDIR")?);
        let own = program.starts_with(&mounted) && image.is_file();
        (own && may_write(&image)).then_some(Self::AppImage(image))
    }

    /// Puts the new version, in `file`, in the place of this one and starts
    /// it. If anything goes wrong the old one stays as it is.
    pub fn take(&self, file: &Path) -> io::Result<()> {
        match self {
            // It waits for this program to end, shows how far it is and
            // starts the new version.
            Self::Windows => begin(Command::new(file).args(["/P", "/R"])),
            Self::Mac(bundle) => {
                replace_bundle(bundle, |to| {
                    let mut unpack = Command::new("/usr/bin/ditto");
                    unpack.args(["-x", "-k"]).arg(file).arg(to).status()
                })?;
                begin(Command::new("/usr/bin/open").arg("-n").arg(bundle))
            }
            Self::AppImage(image) => {
                replace_file(image, file)?;
                let mut next = Command::new(image);
                // Where images cannot be mounted this one was unpacked, and the
                // next has to be, too.
                let folder = std::env::var("APPDIR").unwrap_or_default();
                if folder.contains("appimage_extracted_") {
                    next.env("APPIMAGE_EXTRACT_AND_RUN", "1");
                }
                for name in ["APPIMAGE", "APPDIR", "ARGV0", "OWD"] {
                    next.env_remove(name);
                }
                begin(&mut next)
            }
        }
    }
}

fn begin(command: &mut Command) -> io::Result<()> {
    let quiet = command.stdin(Stdio::null()).stdout(Stdio::null());
    quiet.stderr(Stdio::null()).spawn().map(|_| ())
}

/// Photogon.app around the program inside it. A Mac runs what was only just
/// downloaded from a hidden copy, which cannot be replaced: Photogon has to be
/// moved to Applications first.
fn bundle_of(program: &Path) -> Option<PathBuf> {
    let bundle = program.ancestors().nth(3)?;
    let named = bundle.extension().is_some_and(|e| e == "app");
    let hidden = bundle
        .components()
        .any(|c| c.as_os_str() == "AppTranslocation");
    (named && !hidden).then(|| bundle.to_owned())
}

/// Whether what is beside `path` can be changed.
fn may_write(path: &Path) -> bool {
    let Some(folder) = path.parent() else {
        return false;
    };
    let test = folder.join(format!(".photogon-test-{}", std::process::id()));
    let made = std::fs::create_dir(&test).is_ok();
    made && std::fs::remove_dir(&test).is_ok()
}

fn beside(path: &Path, what: &str) -> io::Result<PathBuf> {
    let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let name = name.to_string_lossy();
    Ok(path.with_file_name(format!(".{name}.{what}")))
}

/// The new file is written beside the old one and then takes its name in one
/// step, so there is never half a program.
fn replace_file(old: &Path, new: &Path) -> io::Result<()> {
    let waiting = beside(old, "new")?;
    let done = std::fs::copy(new, &waiting)
        .and_then(|_| runs_like(old, &waiting))
        .and_then(|()| std::fs::rename(&waiting, old));
    if done.is_err() {
        // Nothing of it stays behind, if it can be helped.
        let _ = std::fs::remove_file(&waiting);
    }
    done
}

/// Gives a file the rights of another, and that to be run.
fn runs_like(old: &Path, new: &Path) -> io::Result<()> {
    let rights = std::fs::metadata(old)?.permissions();
    #[cfg(unix)]
    let rights = {
        use std::os::unix::fs::PermissionsExt;
        std::fs::Permissions::from_mode(rights.mode() | 0o500)
    };
    std::fs::set_permissions(new, rights)
}

/// The same for Photogon.app, which is a folder. `unpack` puts the new one
/// into the folder it is given.
fn replace_bundle(
    bundle: &Path,
    unpack: impl FnOnce(&Path) -> io::Result<std::process::ExitStatus>,
) -> io::Result<()> {
    let (waiting, old) = (beside(bundle, "new")?, beside(bundle, "old")?);
    for left in [&waiting, &old].into_iter().filter(|p| p.exists()) {
        std::fs::remove_dir_all(left)?;
    }
    std::fs::create_dir(&waiting)?;
    let swap = || {
        let whole = unpack(&waiting)?.success();
        let new = waiting.join("Photogon.app");
        if !whole || !new.join("Contents/MacOS/Photogon").is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        std::fs::rename(bundle, &old)?;
        std::fs::rename(&new, bundle).inspect_err(|_| {
            // Back to how it was.
            if let Err(e) = std::fs::rename(&old, bundle) {
                log::error!("the old version is at {}: {e}", old.display());
            }
        })
    };
    let done = swap();
    for left in [&waiting, &old] {
        // The old one goes only when the new one is there.
        if bundle.exists() && left.exists() {
            let _ = std::fs::remove_dir_all(left);
        }
    }
    done
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
