//! Collects "this could not be carried over" notes, one line per problem.

use std::collections::BTreeMap;

/// Problems grouped by description, with the layers each one affects.
#[derive(Debug, Default)]
pub struct Warnings {
    items: BTreeMap<String, Vec<String>>,
}

impl Warnings {
    /// A problem with the file as a whole.
    pub fn file(&mut self, problem: &str) {
        self.items.entry(problem.to_owned()).or_default();
    }

    /// A problem with one layer.
    pub fn layer(&mut self, problem: &str, layer: &str) {
        let names = self.items.entry(problem.to_owned()).or_default();
        if !names.iter().any(|n| n == layer) {
            names.push(layer.to_owned());
        }
    }

    pub fn into_list(self) -> Vec<String> {
        self.items
            .into_iter()
            .map(|(problem, names)| {
                if names.is_empty() {
                    problem
                } else {
                    format!("{problem} (layers: {})", names.join(", "))
                }
            })
            .collect()
    }
}
