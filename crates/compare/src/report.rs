//! The table of all files, and the counts for each folder.

use std::collections::BTreeMap;
use std::fmt::Write;

use photogon_core::Depth;

use crate::check::Checked;
use crate::layout::Placed;
use crate::look::Kind;
use crate::measure::{Grade, Measure};

pub const HEAD: &str = "file\tpicture\tgrade\taverage\tlargest\t% off\tdrawn again\taverage\tlargest\t% off\twritten by\tnotes\n";

pub const PLACES: &str = "file\tlayer\tlines in Photoshop\tin Photogon\tleft\tright\ttop\tbottom\n";

/// A line for each text of the file that was set again in a font with the
/// same widths.
pub fn places(name: &str, c: &Checked) -> String {
    let line = |p: &Placed| {
        let layer = p.layer.replace(['\t', '\n', '\r'], " ");
        let ((a, b), [left, right, top, bottom]) = (p.lines, p.off);
        format!("{name}\t{layer}\t{a}\t{b}\t{left}\t{right}\t{top}\t{bottom}\n")
    };
    c.placed.iter().map(line).collect()
}

fn numbers(m: &Measure) -> String {
    let grade = m.grade().name();
    format!("{grade}\t{:.2}\t{:.1}\t{:.1}", m.average, m.largest, m.off)
}

/// The file's line in the table.
pub fn line(name: &str, c: &Checked) -> String {
    let bits = match c.depth {
        Depth::Eight => 8,
        Depth::Sixteen => 16,
        Depth::Float => 32,
    };
    let kind = match c.kind {
        Kind::Rgb | Kind::Light => "RGB/Gray",
        Kind::Lab => "Lab",
        Kind::Inks => "CMYK",
    };
    let mut notes = c.warnings.clone();
    let again = match &c.redrawn {
        Some(Ok(m)) => numbers(m),
        Some(Err(why)) => {
            notes.insert(0, why.clone());
            "not measured\t\t\t".to_owned()
        }
        None => "-\t\t\t".to_owned(),
    };
    let (w, h) = c.size;
    let notes = notes.join(" | ").replace(['\t', '\n'], " ");
    let opens = numbers(&c.opens);
    format!(
        "{name}\t{w}x{h} {kind} {bits}\t{opens}\t{again}\t{}\t{notes}\n",
        c.writer
    )
}

#[derive(Default)]
struct Count([usize; 3], usize);

impl Count {
    fn add(&mut self, grade: Option<Grade>) {
        match grade {
            Some(g) => self.0[g as usize] += 1,
            None => self.1 += 1,
        }
    }

    fn cells(&self) -> String {
        let [matched, close, different] = self.0;
        format!("{matched:>8}{close:>7}{different:>11}")
    }
}

/// Matched, close and different files for each folder.
#[derive(Default)]
pub struct Summary(BTreeMap<String, [Count; 2]>);

impl Summary {
    pub fn add(&mut self, name: &str, c: &Checked) {
        let folder = name.rsplit_once('/').map_or("", |(f, _)| f);
        let again = c.redrawn.as_ref();
        for key in [folder, "~ all"] {
            let [opens, redrawn] = self.0.entry(key.to_owned()).or_default();
            opens.add(Some(c.opens.grade()));
            if let Some(m) = again {
                redrawn.add(m.as_ref().ok().map(Measure::grade));
            }
        }
    }

    pub fn text(&self) -> String {
        let mut out = format!(
            "{:<60}|{:>26} |{:>26}{:>14}\n",
            "", "as it opens", "drawn again", "not measured"
        );
        for (folder, [opens, redrawn]) in &self.0 {
            let folder: String = folder.trim_start_matches("~ ").chars().take(59).collect();
            let (a, b) = (opens.cells(), redrawn.cells());
            // Writing to a string cannot fail.
            let _ = writeln!(out, "{folder:<60}|{a} |{b}{:>14}", redrawn.1);
        }
        out.push_str("Each three numbers: matched, close, different.\n");
        out
    }
}
