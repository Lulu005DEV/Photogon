//! How the tool strip is arranged. Tools are named by their label so a file
//! written by another version never points at the wrong tool.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolbarPrefs {
    /// Tools taken off the strip. They stay under the Extra Tools button.
    pub hidden: Vec<String>,
    /// Names of the group keys in the order the strip shows them. Groups not
    /// named here follow in the standard order.
    pub order: Vec<String>,
    /// One column of buttons instead of two.
    pub one_column: bool,
}

impl ToolbarPrefs {
    /// Drops repeats, so a hand-edited file cannot grow without end.
    pub fn sanitised(mut self) -> Self {
        let mut seen = Vec::new();
        self.hidden.retain(|n| {
            let fresh = !seen.contains(n);
            seen.push(n.clone());
            fresh
        });
        let mut seen = Vec::new();
        self.order.retain(|n| {
            let fresh = !seen.contains(n);
            seen.push(n.clone());
            fresh
        });
        self.hidden.truncate(200);
        self.order.truncate(200);
        self
    }

    pub fn is_hidden(&self, label: &str) -> bool {
        self.hidden.iter().any(|n| n == label)
    }
}
