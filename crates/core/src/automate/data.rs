//! Using variables: reading data sets from a table, applying one to the
//! document, and writing a file for each.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use super::{Fonts, Table};
use crate::LayerId;
use crate::doc::{Bind, DataSet, Document, LayerKind, Variables};
use crate::io::sizes::{Done, plain};
use crate::io::{ExportFormat, Options};

/// Changes the words of a text layer and draws them.
pub fn set_text(doc: &mut Document, id: LayerId, text: &str, fonts: &Fonts) -> Result<(), String> {
    let Some(layer) = doc.layer_mut(id) else {
        return Err("the layer is gone".to_owned());
    };
    if layer.props.locks.pixels {
        return Err(format!("\"{}\" is locked", layer.props.name));
    }
    let LayerKind::Text(spec) = &mut layer.props.kind else {
        return Err(format!("\"{}\" is not a text layer", layer.props.name));
    };
    spec.text = text.to_owned();
    let mut library = fonts
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    library.fit(spec);
    let plane = library.render(spec);
    doc.set_drawn(id, plane);
    Ok(())
}

fn truth(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "yes" | "true" | "1" | "on" | "show" | "visible" => Some(true),
        "no" | "false" | "0" | "off" | "hide" | "hidden" | "" => Some(false),
        _ => None,
    }
}

/// Gives every variable its value from `set`. A variable the set has no
/// value for keeps what it has. What could not be applied comes back as notes.
pub fn apply_set(doc: &mut Document, set: &DataSet, fonts: &Fonts) -> Vec<String> {
    let mut notes = Vec::new();
    let bindings = doc.extras.variables.bindings.clone();
    for b in bindings {
        let Some(value) = set.values.get(&b.name) else {
            continue;
        };
        let done = match b.kind {
            Bind::Text => set_text(doc, b.layer, value, fonts),
            Bind::Visible => match (truth(value), doc.layer_mut(b.layer)) {
                (Some(on), Some(layer)) => {
                    layer.props.visible = on;
                    Ok(())
                }
                (None, _) => Err(format!("\"{value}\" is not yes or no")),
                (_, None) => Err("the layer is gone".to_owned()),
            },
        };
        if let Err(e) = done {
            notes.push(format!("{}: {e}.", b.name));
        }
    }
    notes
}

/// Adds the rows of `table` as data sets. Columns that no variable is called
/// are left out (and said so); `replace` first removes the data sets there are.
pub fn import_table(vars: &mut Variables, table: &Table, replace: bool) -> Vec<String> {
    let known = |name: &String| vars.bindings.iter().any(|b| &b.name == name);
    let columns: Vec<Option<&String>> =
        table.header.iter().map(|h| known(h).then_some(h)).collect();
    let mut notes: Vec<String> = table
        .header
        .iter()
        .zip(&columns)
        .filter(|(_, c)| c.is_none())
        .map(|(h, _)| format!("The column \"{h}\" matches no variable and was left out."))
        .collect();
    if columns.iter().all(Option::is_none) {
        notes.push("No column matches a variable, so no data set was added.".to_owned());
        return notes;
    }
    if replace {
        vars.sets.clear();
    }
    for row in &table.rows {
        let values: BTreeMap<String, String> = columns
            .iter()
            .zip(row)
            .filter_map(|(c, v)| c.map(|name| (name.clone(), v.clone())))
            .collect();
        let name = row
            .iter()
            .find(|v| !v.trim().is_empty())
            .cloned()
            .unwrap_or_else(|| format!("Data set {}", vars.sets.len() + 1));
        vars.sets.push(DataSet { name, values });
    }
    notes
}

/// Writes one file for each data set: the document with that set applied.
/// File names are `stem_` and the set's name; two sets with one name get a
/// number.
pub fn export_sets(
    doc: &Document,
    fonts: &Fonts,
    folder: &Path,
    stem: &str,
    format: ExportFormat,
    options: Options,
) -> Result<Done, String> {
    if doc.extras.variables.sets.is_empty() {
        return Err("the document has no data sets".to_owned());
    }
    std::fs::create_dir_all(folder).map_err(|e| format!("cannot make the folder: {e}"))?;
    let mut done = Done::default();
    let mut used = HashSet::new();
    for set in &doc.extras.variables.sets {
        let mut copy = doc.clone();
        done.notes.extend(apply_set(&mut copy, set, fonts));
        let base = format!("{stem}_{}", plain(&set.name).trim());
        let name = (1..)
            .map(|n| match n {
                1 => base.clone(),
                n => format!("{base}_{n}"),
            })
            .find(|n| used.insert(n.to_lowercase()))
            .unwrap_or_else(|| base.clone());
        let path = folder.join(format!("{name}.{}", format.extension()));
        let notes = crate::io::export_with(&copy, &path, format, options)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        done.notes.extend(notes);
        done.files.push(path);
    }
    done.notes.dedup();
    Ok(done)
}
