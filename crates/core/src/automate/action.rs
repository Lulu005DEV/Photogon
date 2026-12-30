//! Actions: named lists of steps, kept in Photogon's own file format. Photoshop
//! `.atn` files are not read.

use serde::{Deserialize, Serialize};

use super::Step;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Action {
    pub name: String,
    /// What it is for, in the person's own words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub steps: Vec<Step>,
}

const KIND: &str = "photogon-actions";

/// What an actions file holds. `version` is for later changes to the format.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActionFile {
    pub kind: String,
    pub version: u32,
    pub actions: Vec<Action>,
}

impl ActionFile {
    pub fn new(actions: Vec<Action>) -> Self {
        Self {
            kind: KIND.to_owned(),
            version: 1,
            actions,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Reads an actions file, saying plainly what is wrong with one that is
    /// not (a Photoshop `.atn` file is binary and lands here).
    pub fn from_json(text: &str) -> Result<Self, String> {
        let file: Self = serde_json::from_str(text).map_err(|e| {
            format!(
                "this is not a Photogon actions file ({e}). Photoshop .atn files cannot be read"
            )
        })?;
        if file.kind != KIND {
            return Err("this is not a Photogon actions file".to_owned());
        }
        if file.version > 1 {
            return Err("this actions file was made by a newer Photogon".to_owned());
        }
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transform::Turn;

    #[test]
    fn round_trips_and_refuses_strangers() {
        let file = ActionFile::new(vec![Action {
            name: "Small".into(),
            description: String::new(),
            steps: vec![
                Step::Fit {
                    width: 800,
                    height: 800,
                    enlarge: false,
                },
                Step::Turn(Turn::Half),
                Step::Flatten,
            ],
        }]);
        assert_eq!(ActionFile::from_json(&file.to_json()).as_ref(), Ok(&file));
        assert!(ActionFile::from_json("8BAT\u{0}\u{1}").is_err());
        assert!(
            ActionFile::from_json("{\"kind\":\"other\",\"version\":1,\"actions\":[]}").is_err()
        );
    }
}
