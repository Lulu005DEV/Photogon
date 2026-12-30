//! Variables: names tied to a text layer or to a layer's visibility, and the
//! data sets (rows of a table) that give them values. Applying a data set
//! changes the document, so it goes through undo like anything else.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::LayerId;

/// What a variable changes about its layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bind {
    /// The words of a text layer.
    Text,
    /// Whether a layer shows (yes, no, true, false, 1, 0, on, off).
    Visible,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub name: String,
    pub kind: Bind,
    pub layer: LayerId,
}

/// One row of the table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataSet {
    pub name: String,
    pub values: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Variables {
    #[serde(default)]
    pub bindings: Vec<Binding>,
    #[serde(default)]
    pub sets: Vec<DataSet>,
}

impl Variables {
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty() && self.sets.is_empty()
    }

    /// Defines a variable. Names are compared without regard to case.
    pub fn define(&mut self, name: &str, kind: Bind, layer: LayerId) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.contains([',', '"', '\n']) {
            return Err("a variable needs a name without commas or quotation marks".to_owned());
        }
        if self
            .bindings
            .iter()
            .any(|b| b.name.eq_ignore_ascii_case(name))
        {
            return Err(format!("there is already a variable called {name}"));
        }
        self.bindings.push(Binding {
            name: name.to_owned(),
            kind,
            layer,
        });
        Ok(())
    }

    /// Takes a variable away, and its value in every data set.
    pub fn remove(&mut self, name: &str) {
        self.bindings.retain(|b| b.name != name);
        self.sets.iter_mut().for_each(|s| {
            s.values.remove(name);
        });
    }
}
