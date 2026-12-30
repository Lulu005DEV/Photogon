//! Which kinds of file Save As and Save a Copy list, and in what order.

use photogon_core::io::SaveKind;
use serde::{Deserialize, Serialize};

/// Kinds are known by their usual ending. Those that are not in `order` come
/// after it, so a kind added later is not lost.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveFormats {
    order: Vec<String>,
    hidden: Vec<String>,
}

fn key(kind: SaveKind) -> &'static str {
    kind.filter().1[0]
}

impl SaveFormats {
    /// Every kind in the chosen order, and whether it is listed.
    pub fn all(&self) -> Vec<(SaveKind, bool)> {
        let place = |k: SaveKind| {
            let at = self.order.iter().position(|o| o == key(k));
            at.unwrap_or(usize::MAX)
        };
        let mut kinds = SaveKind::ALL.to_vec();
        kinds.sort_by_key(|&k| place(k));
        let on = |k: SaveKind| !self.hidden.iter().any(|h| h == key(k));
        kinds.into_iter().map(|k| (k, on(k))).collect()
    }

    /// The kinds to list. There is always at least the project file.
    pub fn listed(&self) -> Vec<SaveKind> {
        let on = self.all().into_iter().filter(|k| k.1);
        let list: Vec<SaveKind> = on.map(|k| k.0).collect();
        if list.is_empty() {
            return vec![SaveKind::Project];
        }
        list
    }

    pub fn show(&mut self, kind: SaveKind, on: bool) {
        self.hidden.retain(|h| h != key(kind));
        if !on {
            self.hidden.push(key(kind).to_owned());
        }
    }

    /// Moves the kind at `from` of the whole list to `to`.
    pub fn move_to(&mut self, from: usize, to: usize) {
        let mut kinds: Vec<SaveKind> = self.all().into_iter().map(|k| k.0).collect();
        if from < kinds.len() && to < kinds.len() {
            let kind = kinds.remove(from);
            kinds.insert(to, kind);
        }
        self.order = kinds.into_iter().map(|k| key(k).to_owned()).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_hidden_and_put_in_order() {
        let mut f = SaveFormats::default();
        assert_eq!(f.listed(), SaveKind::ALL);
        f.move_to(7, 0);
        f.show(SaveKind::Psb, false);
        let list = f.listed();
        assert_eq!(list[..3], [SaveKind::Png, SaveKind::Project, SaveKind::Psd]);
        assert_eq!(list.len(), SaveKind::ALL.len() - 1);
        for k in SaveKind::ALL {
            f.show(k, false);
        }
        assert_eq!(f.listed(), [SaveKind::Project]);
        // A kind this version does not know does no harm.
        let odd: SaveFormats =
            serde_json::from_str(r#"{"order":["xyz","psd"],"hidden":["abc"]}"#).unwrap_or_default();
        assert_eq!(odd.listed()[0], SaveKind::Psd);
    }
}
