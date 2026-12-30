//! Droplets: a small file that, when pictures are dropped on it, runs a saved
//! job on them. On Windows it is a `.cmd` file next to a job file. UNTESTED on
//! a real Windows desktop (dropping files onto a file is a desktop feature);
//! the command it runs is tested here and under Wine.
//!
//! On other systems the launcher is a shell script (`.sh`), which takes the
//! file names after its own name. Dropping files on a script is not something
//! those desktops do, so nothing here claims it; macOS is UNTESTED.

use std::path::{Path, PathBuf};

use photogon_core::automate::{Job, JobFile};

/// What was written.
pub struct Droplet {
    pub launcher: PathBuf,
    pub job_file: PathBuf,
}

/// The launcher's extension: `cmd` on Windows, `sh` elsewhere.
pub const EXTENSION: &str = if cfg!(windows) { "cmd" } else { "sh" };

/// The text of the launcher on Windows: it runs the program with the job file that sits
/// next to it, and the files that were dropped.
pub fn launcher_text(exe: &Path, job_name: &str) -> String {
    let lines = [
        "@echo off".to_owned(),
        "rem A Photogon droplet: drop pictures or folders on this file.".to_owned(),
        format!("\"{}\" --droplet \"%~dp0{job_name}\" %*", exe.display()),
    ];
    lines.join("\r\n") + "\r\n"
}

/// The text of the launcher elsewhere: the same, as a shell script.
pub fn launcher_text_sh(exe: &Path, job_name: &str) -> String {
    let exe = exe.display().to_string().replace('\'', "'\\''");
    format!(
        "#!/bin/sh\n# A Photogon droplet: run this file with pictures or folders after its name.\n\
         exec '{exe}' --droplet \"$(dirname \"$0\")/{job_name}\" \"$@\"\n"
    )
}

/// Writes the launcher at `launcher` (its extension is made `cmd` or `sh` to
/// suit this system) and the job file beside it.
pub fn create(job: &Job, launcher: &Path, exe: &Path) -> Result<Droplet, String> {
    if let Some(problem) = job.problem() {
        return Err(problem);
    }
    let stem = launcher
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("the droplet needs a file name")?;
    // Characters that mean something to a command interpreter, either kind.
    if stem.contains(['%', '"', '^', '&', '|', '<', '>', '!', '$', '`', '\\']) {
        return Err("the droplet's name may not contain % \" ^ & | < > ! $ ` or \\".to_owned());
    }
    let exe_text = exe.display().to_string();
    if exe_text.contains(['%', '"', '^', '!']) {
        return Err("the program's own folder name has characters a droplet cannot use".to_owned());
    }
    let launcher = launcher.with_extension(EXTENSION);
    let job_name = format!("{stem}.droplet.json");
    let job_file = launcher.with_file_name(&job_name);
    let write = |path: &Path, text: String| {
        std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
    };
    write(&job_file, JobFile::new(job.clone()).to_json())?;
    let text = if cfg!(windows) {
        launcher_text(exe, &job_name)
    } else {
        launcher_text_sh(exe, &job_name)
    };
    write(&launcher, text)?;
    make_runnable(&launcher)?;
    Ok(Droplet { launcher, job_file })
}

/// A script has to be marked as a program before it can be run.
#[cfg(unix)]
fn make_runnable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("cannot make {} runnable: {e}", path.display()))
}

#[cfg(not(unix))]
fn make_runnable(_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_launcher_runs_the_job_next_to_it_with_the_arguments() {
        let text = launcher_text_sh(Path::new("/opt/Photogon's/photogon"), "A.droplet.json");
        assert!(text.starts_with("#!/bin/sh\n"));
        assert!(
            text.contains("exec '/opt/Photogon'\\''s/photogon' --droplet"),
            "{text}"
        );
        assert!(
            text.contains("\"$(dirname \"$0\")/A.droplet.json\" \"$@\""),
            "{text}"
        );
    }

    #[test]
    fn the_windows_launcher_keeps_windows_line_ends() {
        let text = launcher_text(Path::new("C:\\Photogon\\photogon.exe"), "A.droplet.json");
        assert!(text.contains("--droplet \"%~dp0A.droplet.json\" %*"));
        assert!(text.lines().count() == 3 && text.contains("\r\n"));
    }
}
