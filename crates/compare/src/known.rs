//! The grades reached before, kept with the source, so that a change which
//! loses one is noticed.

use std::collections::BTreeMap;
use std::path::Path;

use crate::measure::Grade;

/// A file's grades as it opens and with everything drawn again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pair {
    pub opens: Grade,
    pub redrawn: Option<Grade>,
}

pub type Known = BTreeMap<String, Pair>;

pub fn read(path: &Path) -> Result<Known, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let line = |line: &str| {
        let mut parts = line.split('\t');
        let name = parts.next()?.to_owned();
        let opens = Grade::by_name(parts.next()?)?;
        let redrawn = parts.next().and_then(Grade::by_name);
        Some((name, Pair { opens, redrawn }))
    };
    Ok(text.lines().filter_map(line).collect())
}

pub fn write(known: &Known, path: &Path) -> Result<(), String> {
    let name = |g: Option<Grade>| g.map_or("-", Grade::name);
    let lines: Vec<String> = known
        .iter()
        .map(|(file, p)| format!("{file}\t{}\t{}\n", p.opens.name(), name(p.redrawn)))
        .collect();
    std::fs::write(path, lines.concat()).map_err(|e| format!("{}: {e}", path.display()))
}

/// What got worse since `before`. Files that were not measured now, for want
/// of the file or of a font, are not among them.
pub fn lost(before: &Known, now: &Known) -> Vec<String> {
    let mut out = Vec::new();
    for (file, old) in before {
        let Some(new) = now.get(file) else {
            continue;
        };
        let mut look = |what: &str, old: Option<Grade>, new: Option<Grade>| {
            if let (Some(old), Some(new)) = (old, new)
                && new > old
            {
                let (old, new) = (old.name(), new.name());
                out.push(format!("{file} ({what}): was {old}, is {new}"));
            }
        };
        look("as it opens", Some(old.opens), Some(new.opens));
        look("drawn again", old.redrawn, new.redrawn);
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn pair(opens: Grade, redrawn: Option<Grade>) -> Pair {
        Pair { opens, redrawn }
    }

    #[test]
    fn only_what_got_worse_is_reported() {
        use Grade::{Close, Different, Matched};
        let before = Known::from([
            ("better".to_owned(), pair(Different, None)),
            ("gone".to_owned(), pair(Matched, None)),
            ("no font".to_owned(), pair(Matched, Some(Matched))),
            ("worse".to_owned(), pair(Matched, Some(Close))),
        ]);
        let now = Known::from([
            ("better".to_owned(), pair(Matched, None)),
            ("new".to_owned(), pair(Different, None)),
            ("no font".to_owned(), pair(Matched, None)),
            ("worse".to_owned(), pair(Close, Some(Different))),
        ]);
        let lost = lost(&before, &now);
        assert_eq!(lost.len(), 2, "{lost:?}");
        assert!(lost.iter().all(|l| l.starts_with("worse")));
    }

    #[test]
    fn grades_survive_being_written() {
        let path = std::env::temp_dir().join(format!("known-{}.tsv", std::process::id()));
        let all = Known::from([
            ("a/b c.psd".to_owned(), pair(Grade::Close, None)),
            (
                "d.psb".to_owned(),
                pair(Grade::Matched, Some(Grade::Different)),
            ),
        ]);
        write(&all, &path).unwrap();
        assert_eq!(read(&path).unwrap(), all);
        std::fs::remove_file(&path).unwrap();
    }
}
