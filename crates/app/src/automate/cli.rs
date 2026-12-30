//! Running a saved job with no window: `photogon --droplet job.json pictures…`
//! (what a droplet runs) and `photogon --run-job job.json pictures…`.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use photogon_core::automate::{JobFile, Report, collect, run_batch};
use photogon_core::text::FontLibrary;

/// A job to run, from the command line.
#[derive(Debug, PartialEq)]
pub struct Command {
    pub job: PathBuf,
    pub inputs: Vec<PathBuf>,
    /// Do not open a message window when the job ends.
    pub quiet: bool,
}

/// Reads the arguments (after the program name). `None` means they do not
/// ask for a job, and the window starts as usual.
pub fn parse(args: &[PathBuf]) -> Option<Command> {
    let first = args.first()?.to_str()?;
    if first != "--droplet" && first != "--run-job" {
        return None;
    }
    let mut rest = args[1..].iter().filter(|a| a.as_os_str() != "--quiet");
    let job = rest.next()?.clone();
    Some(Command {
        job,
        inputs: rest.cloned().collect(),
        quiet: args.iter().any(|a| a.as_os_str() == "--quiet"),
    })
}

/// Runs the job. The report goes beside the job file as `.log.txt`; the
/// answer is whether every picture worked.
pub fn run(command: &Command) -> bool {
    let (text, ok) = match work(command) {
        Ok(report) => (
            report.summary(),
            report.failed() == 0 && !report.files.is_empty(),
        ),
        Err(why) => (why, false),
    };
    say(command, &text);
    ok
}

fn work(command: &Command) -> Result<Report, String> {
    let text = std::fs::read_to_string(&command.job)
        .map_err(|e| format!("Cannot read the job file {}: {e}", command.job.display()))?;
    let job = JobFile::from_json(&text)?.job;
    let files = collect(&command.inputs, job.subfolders);
    if files.is_empty() {
        return Err(
            "There was nothing to do: no pictures Photogon can open were given.".to_owned(),
        );
    }
    let fonts = Arc::new(Mutex::new(FontLibrary::new(crate::fonts::bundled())));
    let cancel = Arc::new(AtomicBool::new(false));
    let report = run_batch(&job, &files, &fonts, &cancel, &mut |_, _, _| {});
    let log = command.job.with_extension("log.txt");
    if let Err(e) = std::fs::write(&log, report.to_text()) {
        return Err(format!(
            "{}\nThe report could not be written: {e}",
            report.summary()
        ));
    }
    Ok(report)
}

/// Tells the person how it went: a message window on Windows (the program has
/// no console there), the console elsewhere.
fn say(command: &Command, text: &str) {
    eprintln!("{text}");
    if command.quiet || !cfg!(windows) {
        return;
    }
    rfd::MessageDialog::new()
        .set_title("Photogon")
        .set_description(format!(
            "{text}\n\nThe report is next to the job file ({}).",
            command.job.with_extension("log.txt").display()
        ))
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn only_the_job_flags_start_a_job() {
        assert_eq!(parse(&args(&["a.png"])), None);
        assert_eq!(parse(&args(&["--smoke-test"])), None);
        assert_eq!(parse(&args(&["--droplet"])), None);
        let c = parse(&args(&["--droplet", "d.json", "a.png", "--quiet", "dir"])).unwrap_or_else(
            || Command {
                job: PathBuf::new(),
                inputs: vec![],
                quiet: false,
            },
        );
        assert_eq!(c.job, PathBuf::from("d.json"));
        assert_eq!(c.inputs, args(&["a.png", "dir"]));
        assert!(c.quiet);
    }
}
