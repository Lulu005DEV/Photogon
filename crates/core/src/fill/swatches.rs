//! Colour swatches: a set that comes with Photogon, which the person can add
//! to and trim. The whole list is kept in one JSON file.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::color::Rgba8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Swatch {
    pub name: String,
    pub color: Rgba8,
}

/// The swatches that come with Photogon, chosen for it.
pub fn builtin() -> Vec<Swatch> {
    let list: [(&str, [u8; 3]); 30] = [
        ("Black", [0, 0, 0]),
        ("Charcoal", [51, 51, 51]),
        ("Gray", [128, 128, 128]),
        ("Silver", [190, 190, 190]),
        ("Paper", [240, 238, 232]),
        ("White", [255, 255, 255]),
        ("Red", [215, 38, 38]),
        ("Vermilion", [232, 83, 38]),
        ("Orange", [244, 148, 30]),
        ("Amber", [250, 190, 50]),
        ("Yellow", [248, 226, 60]),
        ("Lime", [160, 205, 52]),
        ("Green", [46, 160, 74]),
        ("Forest", [24, 94, 58]),
        ("Teal", [20, 150, 150]),
        ("Cyan", [50, 195, 230]),
        ("Sky", [120, 180, 240]),
        ("Blue", [40, 90, 210]),
        ("Navy", [20, 36, 100]),
        ("Indigo", [80, 52, 170]),
        ("Violet", [140, 80, 200]),
        ("Magenta", [205, 50, 160]),
        ("Pink", [244, 140, 180]),
        ("Maroon", [110, 24, 48]),
        ("Brown", [120, 74, 40]),
        ("Tan", [196, 154, 108]),
        ("Sand", [226, 204, 160]),
        ("Olive", [118, 120, 44]),
        ("Slate", [84, 100, 120]),
        ("Rose", [200, 110, 120]),
    ];
    list.iter()
        .map(|&(name, c)| Swatch {
            name: name.to_owned(),
            color: [c[0], c[1], c[2], 255],
        })
        .collect()
}

/// Reads the swatches from `path`. A missing file gives the built-in set; a
/// file that cannot be read does too, with a note saying so.
pub fn load(path: &Path) -> (Vec<Swatch>, Vec<String>) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return (builtin(), Vec::new());
    };
    match serde_json::from_str::<Vec<Swatch>>(&text) {
        Ok(list) => (list, Vec::new()),
        Err(e) => (
            builtin(),
            vec![format!(
                "The swatches file {} could not be read ({e}); the built-in swatches are shown.",
                path.display()
            )],
        ),
    }
}

pub fn save(path: &Path, list: &[Swatch]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(list).map_err(std::io::Error::other)?;
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("photogon-swatches-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("swatches.json")
    }

    #[test]
    fn a_missing_file_gives_the_built_in_set_with_distinct_colours() {
        let (list, notes) = load(&temp("missing"));
        assert!(notes.is_empty());
        assert_eq!(list, builtin());
        let mut colours: Vec<_> = list.iter().map(|s| s.color).collect();
        colours.sort_unstable();
        colours.dedup();
        assert_eq!(colours.len(), list.len());
    }

    #[test]
    fn a_saved_list_comes_back_exactly_and_a_broken_file_is_reported() {
        let path = temp("round");
        let mut list = builtin();
        list.truncate(3);
        list.push(Swatch {
            name: "Mine".into(),
            color: [1, 2, 3, 255],
        });
        save(&path, &list).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(load(&path), (list, Vec::new()));
        std::fs::write(&path, "not json").unwrap_or_else(|e| panic!("{e}"));
        let (shown, notes) = load(&path);
        assert_eq!(shown, builtin());
        assert_eq!(notes.len(), 1);
    }
}
