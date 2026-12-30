#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use photogon_core::paint::preset::{self, BrushPreset};
use photogon_core::paint::{BrushImages, BrushSettings, Mask, TipKind};

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("photogon-presets-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn sample(name: &str) -> BrushPreset {
    let mask = Mask::new(2, 2, vec![0, 90, 180, 255]).unwrap();
    let settings = BrushSettings {
        size: 33.0,
        spacing: 0.4,
        tip: TipKind::Sampled,
        ..BrushSettings::default()
    };
    BrushPreset {
        name: name.to_owned(),
        folder: String::new(),
        settings,
        images: BrushImages {
            tip: Some(Arc::new(mask)),
            texture: None,
            dual: None,
        },
        mixing: None,
    }
}

#[test]
fn a_preset_with_a_picture_comes_back_the_same() {
    let d = dir("round");
    preset::save(&d, &sample("Chalk & Dust!")).unwrap();
    let (all, notes) = preset::load_all(&d);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].name, "Chalk & Dust!");
    assert_eq!(all[0].settings.size, 33.0);
    assert_eq!(all[0].settings.tip, TipKind::Sampled);
    assert_eq!(
        all[0].images.tip.as_deref(),
        sample("x").images.tip.as_deref()
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn saving_again_replaces_and_removing_deletes_every_file() {
    let d = dir("replace");
    preset::save(&d, &sample("Soft")).unwrap();
    let mut plain = sample("Soft");
    plain.images = BrushImages::default();
    plain.settings.tip = TipKind::Round;
    preset::save(&d, &plain).unwrap();
    let (all, _) = preset::load_all(&d);
    assert_eq!(all.len(), 1);
    assert!(
        all[0].images.tip.is_none(),
        "the old picture must not linger"
    );
    preset::remove(&d, "Soft");
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_broken_or_incomplete_preset_is_reported_and_the_rest_still_load() {
    let d = dir("broken");
    preset::save(&d, &sample("Good")).unwrap();
    std::fs::write(d.join("junk.json"), "{ not json").unwrap();
    preset::save(&d, &sample("Lost")).unwrap();
    std::fs::remove_file(d.join("lost.tip.png")).unwrap();
    let (all, notes) = preset::load_all(&d);
    assert_eq!(
        all.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["Good"]
    );
    assert_eq!(notes.len(), 2, "{notes:?}");
    let (none, quiet) = preset::load_all(&d.join("missing"));
    assert!(none.is_empty() && quiet.is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn names_become_safe_file_names() {
    assert_eq!(preset::slug("Chalk & Dust!"), "chalk---dust");
    assert_eq!(preset::slug("../../etc/passwd"), "etc-passwd");
    assert_eq!(preset::slug("***"), "brush");
    assert!(preset::slug(&"a".repeat(200)).len() <= 60);
}
