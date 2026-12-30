//! Gradients with names: a few built in, the rest kept as files.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{ColorRamp, Stop};
use crate::color::Rgba8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NamedRamp {
    pub name: String,
    pub ramp: ColorRamp,
}

type Stops = &'static [(f32, [u8; 3])];

fn ramp(stops: &[(f32, [u8; 3])]) -> ColorRamp {
    let stops = stops
        .iter()
        .map(|&(pos, c)| Stop::new(pos, [c[0], c[1], c[2], 255]))
        .collect();
    ColorRamp::of(stops).modern()
}

/// The gradients that come with Photogon, drawn for it.
pub fn builtin() -> Vec<NamedRamp> {
    let list: [(&str, Stops); 10] = [
        (
            "Black to white",
            &[(0.0, [0, 0, 0]), (1.0, [255, 255, 255])],
        ),
        (
            "Sunset",
            &[
                (0.0, [40, 20, 90]),
                (0.45, [220, 70, 90]),
                (1.0, [255, 200, 80]),
            ],
        ),
        (
            "Ocean",
            &[
                (0.0, [8, 30, 70]),
                (0.5, [20, 120, 170]),
                (1.0, [190, 240, 235]),
            ],
        ),
        (
            "Forest",
            &[
                (0.0, [10, 40, 25]),
                (0.6, [60, 130, 60]),
                (1.0, [220, 230, 140]),
            ],
        ),
        (
            "Fire",
            &[
                (0.0, [20, 0, 0]),
                (0.35, [170, 20, 0]),
                (0.7, [255, 150, 0]),
                (1.0, [255, 245, 190]),
            ],
        ),
        (
            "Spectrum",
            &[
                (0.0, [255, 0, 0]),
                (0.2, [255, 220, 0]),
                (0.4, [0, 200, 60]),
                (0.6, [0, 200, 230]),
                (0.8, [60, 60, 255]),
                (1.0, [230, 0, 200]),
            ],
        ),
        (
            "Copper",
            &[
                (0.0, [60, 25, 10]),
                (0.5, [200, 115, 60]),
                (1.0, [250, 220, 180]),
            ],
        ),
        (
            "Steel",
            &[
                (0.0, [30, 35, 45]),
                (0.5, [140, 150, 165]),
                (1.0, [240, 244, 250]),
            ],
        ),
        (
            "Mint to violet",
            &[(0.0, [150, 240, 200]), (1.0, [120, 70, 200])],
        ),
        (
            "Dusk",
            &[
                (0.0, [15, 10, 40]),
                (0.5, [90, 60, 140]),
                (1.0, [240, 160, 150]),
            ],
        ),
    ];
    list.iter()
        .map(|(name, stops)| NamedRamp {
            name: (*name).to_owned(),
            ramp: ramp(stops),
        })
        .collect()
}

/// Foreground to background, and foreground to nothing, as real ramps.
pub fn dynamic(fg: Rgba8, bg: Rgba8, fade: bool) -> ColorRamp {
    let to = if fade { [fg[0], fg[1], fg[2], 0] } else { bg };
    ColorRamp::two(fg, to).modern()
}

pub fn save(dir: &Path, named: &NamedRamp) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = serde_json::to_string_pretty(named).map_err(std::io::Error::other)?;
    std::fs::write(file(dir, &named.name), text)
}

pub fn remove(dir: &Path, name: &str) {
    let _ = std::fs::remove_file(file(dir, name));
}

fn file(dir: &Path, name: &str) -> std::path::PathBuf {
    dir.join(format!("{}.json", crate::paint::preset::slug(name)))
}

/// Every saved gradient by name, and a note for each file that did not read.
pub fn load_all(dir: &Path) -> (Vec<NamedRamp>, Vec<String>) {
    let (mut found, mut notes) = (Vec::new(), Vec::new());
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (found, notes);
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let read = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<NamedRamp>(&t).ok())
            .filter(|n| n.ramp.stops.len() >= 2);
        match read {
            Some(mut n) => {
                n.ramp.tidy();
                found.push(n);
            }
            None => notes.push(format!(
                "The gradient file {} could not be read",
                path.display()
            )),
        }
    }
    found.sort_by_key(|n| n.name.to_lowercase());
    (found, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_gradients_are_valid_and_distinct() {
        let all = builtin();
        assert!(all.len() >= 8);
        for n in &all {
            assert!(n.ramp.stops.len() >= 2, "{}", n.name);
            assert!(
                n.ramp.stops.windows(2).all(|w| w[0].pos <= w[1].pos),
                "{}",
                n.name
            );
        }
        let names: std::collections::BTreeSet<_> = all.iter().map(|n| &n.name).collect();
        assert_eq!(names.len(), all.len());
    }

    #[test]
    fn saved_gradients_come_back_and_bad_files_are_reported() {
        let dir = std::env::temp_dir().join(format!("photogon-grad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mine = NamedRamp {
            name: "My ramp!".into(),
            ramp: ramp(&[(0.0, [1, 2, 3]), (0.3, [9, 9, 9]), (1.0, [200, 100, 50])]),
        };
        save(&dir, &mine).unwrap();
        std::fs::write(dir.join("bad.json"), "{").unwrap();
        let (found, notes) = load_all(&dir);
        assert_eq!(found, vec![mine.clone()]);
        assert_eq!(notes.len(), 1);
        remove(&dir, "My ramp!");
        assert!(load_all(&dir).0.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
