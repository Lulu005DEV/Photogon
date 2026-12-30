//! Measures Photogon against Photoshop: opens PSD files that hold
//! Photoshop's own picture of themselves, draws them, and compares.
//! `scripts/compare.sh` runs it; `crates/compare/SOURCES.md` lists the files.

mod check;
mod delta;
mod files;
mod known;
mod layout;
mod look;
mod measure;
mod picture;
mod redraw;
mod report;

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::process::ExitCode;

use photogon_core::cms::{Tone, Working, work_with};
use photogon_core::text::FontLibrary;

use known::{Known, Pair};
use measure::Grade;

const USAGE: &str =
    "photogon-compare FOLDER [--out FOLDER] [--only TEXT] [--known FILE] [--keep FILE]
  FOLDER      holds the reference files
  --out       writes table.tsv and layout.tsv (where lines of type stand)
              there, and pictures of what is not matched
  --only      leaves out files without TEXT in their name
  --known     fails if a grade in FILE is lost
  --keep      writes the grades reached to FILE";

#[derive(Default)]
struct Wishes {
    root: PathBuf,
    out: Option<PathBuf>,
    only: Option<String>,
    known: Option<PathBuf>,
    keep: Option<PathBuf>,
}

fn wishes() -> Option<Wishes> {
    let mut w = Wishes::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => w.out = Some(args.next()?.into()),
            "--only" => w.only = Some(args.next()?),
            "--known" => w.known = Some(args.next()?.into()),
            "--keep" => w.keep = Some(args.next()?.into()),
            _ if arg.starts_with('-') => return None,
            _ => w.root = arg.into(),
        }
    }
    (!w.root.as_os_str().is_empty()).then_some(w)
}

fn run(w: &Wishes) -> Result<bool, String> {
    let known = w.known.as_deref().map(known::read).transpose()?;
    // The files without a profile were made with what Photoshop starts with,
    // where gray is that of paper.
    work_with(Working {
        gray: Tone::Gain(20),
        ..Working::default()
    });
    let mut fonts = FontLibrary::new(files::fonts(&w.root));
    let mut table = report::HEAD.to_owned();
    let mut places = report::PLACES.to_owned();
    let mut summary = report::Summary::default();
    let mut skipped: BTreeMap<String, usize> = BTreeMap::new();
    let mut now = Known::new();
    if let Some(out) = &w.out {
        std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    for file in files::find(&w.root)? {
        let name = &file.name;
        if w.only.as_ref().is_some_and(|t| !name.contains(t)) {
            continue;
        }
        let checked = catch_unwind(AssertUnwindSafe(|| check::check(&file.path, &mut fonts)))
            .unwrap_or_else(|_| Err("CRASHED".to_owned()));
        let checked = match checked {
            Ok(checked) => checked,
            Err(why) => {
                if why.starts_with(char::is_uppercase) {
                    println!("{name}: {why}");
                }
                *skipped.entry(why).or_default() += 1;
                continue;
            }
        };
        table.push_str(&report::line(name, &checked));
        places.push_str(&report::places(name, &checked));
        summary.add(name, &checked);
        let opens = checked.opens.grade();
        let redrawn = checked.redrawn.as_ref();
        let redrawn = redrawn.and_then(|r| Some(r.as_ref().ok()?.grade()));
        if let Some(out) = &w.out
            && (opens, redrawn.unwrap_or(Grade::Matched)) != (Grade::Matched, Grade::Matched)
        {
            picture::save(
                &checked,
                &out.join(format!("{}.png", name.replace('/', "__"))),
            )?;
        }
        now.insert(name.clone(), Pair { opens, redrawn });
    }
    if let Some(out) = &w.out {
        for (file, text) in [("table.tsv", table), ("layout.tsv", places)] {
            std::fs::write(out.join(file), text).map_err(|e| e.to_string())?;
        }
    }
    if let Some(keep) = &w.keep {
        known::write(&now, keep)?;
    }
    print!("{}", summary.text());
    for (why, count) in skipped {
        println!("left out: {count:>4}  {why}");
    }
    let lost = known.map(|k| known::lost(&k, &now)).unwrap_or_default();
    lost.iter().for_each(|l| println!("LOST {l}"));
    Ok(lost.is_empty())
}

fn main() -> ExitCode {
    let Some(w) = wishes() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(&w) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
