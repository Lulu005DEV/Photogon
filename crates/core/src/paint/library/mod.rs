//! The brushes Photogon comes with: about forty tips in five folders, every
//! one drawn by the code here.

mod dry;
mod general;
mod living;
mod sheet;
mod special;
mod wet;

use std::sync::{Arc, OnceLock};

use sheet::Sheet;

use super::preset::BrushPreset;
use super::{BrushImages, BrushSettings, Mask, TipKind};

/// The folders, in the order they are listed.
pub const FOLDERS: [&str; 5] = [
    "General",
    "Dry Media",
    "Wet Media",
    "Bristles, Points and Spray",
    "Special Effects",
];

/// A brush's name, its settings and the pictures it draws with.
type Entry = (&'static str, BrushSettings, BrushImages);

/// Every brush of the library. They are drawn once, the first time.
pub fn library() -> &'static [BrushPreset] {
    static ALL: OnceLock<Vec<BrushPreset>> = OnceLock::new();
    ALL.get_or_init(|| {
        let folders = [
            general::entries(),
            dry::entries(),
            wet::entries(),
            living::entries(),
            special::entries(),
        ];
        FOLDERS
            .iter()
            .zip(folders)
            .flat_map(|(folder, list)| list.into_iter().map(move |e| preset(folder, e)))
            .collect()
    })
}

fn preset(folder: &str, (name, settings, images): Entry) -> BrushPreset {
    let tip = if images.tip.is_some() {
        TipKind::Sampled
    } else {
        settings.tip
    };
    BrushPreset {
        name: name.to_owned(),
        folder: folder.to_owned(),
        settings: BrushSettings { tip, ..settings },
        images,
        mixing: None,
    }
}

fn brush(size: f32) -> BrushSettings {
    BrushSettings {
        size,
        ..BrushSettings::default()
    }
}

fn picture(sheet: Sheet) -> BrushImages {
    BrushImages {
        tip: Some(sheet.tip()),
        ..BrushImages::default()
    }
}

fn textured(images: BrushImages, grain: Arc<Mask>) -> BrushImages {
    BrushImages {
        texture: Some(grain),
        ..images
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn about_forty_brushes_with_names_of_their_own_in_five_folders() {
        let all = library();
        assert!((37..=45).contains(&all.len()), "{}", all.len());
        let names: HashSet<&str> = all.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names.len(), all.len());
        for folder in FOLDERS {
            assert!(all.iter().filter(|b| b.folder == folder).count() >= 6);
        }
    }

    #[test]
    fn every_drawn_tip_has_ink_and_a_clear_rim() {
        for b in library() {
            let Some(tip) = &b.images.tip else {
                continue;
            };
            let (w, h) = (tip.w as usize, tip.h as usize);
            let ink: usize = tip.data.iter().map(|&v| usize::from(v)).sum();
            let share = ink as f32 / (255 * w * h) as f32;
            assert!(share > 0.01, "{} is almost empty: {share}", b.name);
            let rim = (0..w * h)
                .filter(|i| i % w == 0 || i % w == w - 1 || i / w == 0 || i / w == h - 1)
                .map(|i| tip.data[i])
                .max();
            assert!(rim < Some(30), "{} is cut off at its edge: {rim:?}", b.name);
        }
    }
}
