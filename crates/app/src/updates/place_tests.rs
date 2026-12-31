//! Replacing files and folders the way an update does.

#![allow(clippy::unwrap_used)]

use super::*;
use std::fs;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("photogon-place-{name}-{}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn names(dir: &Path) -> Vec<String> {
    let all = fs::read_dir(dir).unwrap();
    let mut out: Vec<_> = all
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    out.sort();
    out
}

#[test]
fn a_program_file_is_replaced_and_can_be_run() {
    let dir = folder("file");
    let (old, new) = (dir.join("Photogon.AppImage"), dir.join("download"));
    fs::write(&old, "old").unwrap();
    fs::write(&new, "new").unwrap();
    replace_file(&old, &new).unwrap();
    assert_eq!(fs::read_to_string(&old).unwrap(), "new");
    assert_eq!(names(&dir), ["Photogon.AppImage", "download"]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&old).unwrap().permissions().mode();
        assert_eq!(mode & 0o100, 0o100, "it may be started");
    }
    // A download that is gone leaves the program alone.
    fs::remove_file(&new).unwrap();
    assert!(replace_file(&old, &new).is_err());
    assert_eq!(names(&dir), ["Photogon.AppImage"]);
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
fn status(code: i32) -> std::process::ExitStatus {
    use std::os::unix::process::ExitStatusExt;
    std::process::ExitStatus::from_raw(code << 8)
}

#[cfg(unix)]
#[test]
fn a_bundle_is_swapped_whole_or_not_at_all() {
    let dir = folder("bundle");
    let bundle = dir.join("Photogon.app");
    let program = "Contents/MacOS/Photogon";
    let fill = |app: &Path, words: &str| {
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(app.join(program), words).unwrap();
    };
    fill(&bundle, "old");
    fs::write(bundle.join("Contents/only-in-the-old-one"), "").unwrap();
    let now = || fs::read_to_string(bundle.join(program)).unwrap();
    // Broken off, or not Photogon.
    let broken = |_: &Path| Ok(status(1));
    let other = |to: &Path| {
        fs::create_dir(to.join("Other.app")).unwrap();
        Ok(status(0))
    };
    assert!(replace_bundle(&bundle, broken).is_err());
    assert!(replace_bundle(&bundle, other).is_err());
    assert_eq!((now().as_str(), names(&dir).len()), ("old", 1));
    let good = |to: &Path| {
        fill(&to.join("Photogon.app"), "new");
        Ok(status(0))
    };
    replace_bundle(&bundle, good).unwrap();
    assert_eq!((now().as_str(), names(&dir).len()), ("new", 1));
    assert!(!bundle.join("Contents/only-in-the-old-one").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn only_a_bundle_that_was_moved_can_be_replaced() {
    let of = |p: &str| bundle_of(Path::new(p));
    let there = "/Applications/Photogon.app";
    assert_eq!(
        of(&format!("{there}/Contents/MacOS/Photogon")),
        Some(there.into())
    );
    let hidden = "/private/var/folders/x/AppTranslocation/12/d/Photogon.app";
    assert_eq!(of(&format!("{hidden}/Contents/MacOS/Photogon")), None);
    assert_eq!(of("/home/me/photogon/target/release/photogon"), None);
}
