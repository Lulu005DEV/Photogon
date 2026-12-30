//! The table-driven filters as a whole: every kind has a settings entry, its
//! defaults sit inside its own ranges, and it runs without producing broken
//! pixels. New kinds are covered here the moment they join `FxKind::ALL`.

#![allow(clippy::unwrap_used)]

use photogon_core::filter::fx::{Ctl, Fx, FxKind, Group, MAX_PARAMS};
use photogon_core::filter::{self, Filter};
use photogon_core::{Document, IRect};

/// A picture with flat areas, an edge, a gradient and a transparent corner.
pub fn scene() -> Document {
    let mut d = Document::new(48, 40, Some([30, 90, 160, 255]));
    let layer = d.active_layer_mut().unwrap();
    for y in 0..40 {
        for x in 0..48 {
            let p = if x > 24 {
                [220, 200, 60, 255]
            } else if y > 28 {
                [(x * 5) as u8, (y * 6) as u8, 120, 255]
            } else {
                continue;
            };
            layer.pixels.set8(x, y, p);
        }
    }
    for y in 0..6 {
        for x in 0..6 {
            layer.pixels.set8(x, y, [0, 0, 0, 0]);
        }
    }
    d
}

#[test]
fn every_kind_has_a_real_entry_with_defaults_inside_its_ranges() {
    assert!(!FxKind::ALL.is_empty());
    for &kind in FxKind::ALL {
        let spec = kind.spec();
        assert_ne!(spec.name, "(missing)", "{kind:?} has no settings entry");
        assert!(spec.params.len() <= MAX_PARAMS, "{}", spec.name);
        let fx = Fx::new(kind);
        assert_eq!(fx, fx.clamped(), "{} defaults leave their range", spec.name);
        for p in spec.params {
            if let Ctl::Choice(names) = p.ctl {
                assert!(!names.is_empty(), "{} {}", spec.name, p.label);
            }
        }
        assert!(!spec.label().is_empty());
    }
}

#[test]
fn every_kind_runs_on_a_scene_and_leaves_valid_pixels() {
    for &kind in FxKind::ALL {
        let mut d = scene();
        let id = d.active.unwrap();
        let name = kind.spec().name;
        assert!(
            filter::apply_to_layer(&mut d, id, Filter::Fx(Fx::new(kind))),
            "{name} did not run"
        );
        let layer = d.layer(id).unwrap();
        for p in layer.pixels.read_rect(IRect::new(0, 0, 48, 40)) {
            assert!(p.iter().all(|v| v.is_finite()), "{name}: {p:?}");
            assert!((0.0..=1.0001).contains(&p[3]), "{name}: alpha {p:?}");
        }
    }
}

#[test]
fn kinds_are_listed_in_menu_groups_and_names_are_unique() {
    // Photoshop has a Grain in its gallery and another among the adjustments,
    // so a name is only one of a kind within the gallery and outside of it.
    for gallery in [true, false] {
        let kinds = FxKind::ALL.iter().map(|k| k.spec());
        let own = kinds.filter(|s| s.gallery == gallery);
        let mut names: Vec<&str> = own.map(|s| s.name).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len(), "two filters share a name");
    }
    let grouped: usize = Group::MENU
        .iter()
        .chain(&[Group::Other, Group::Adjust, Group::Camera])
        .chain(&Group::GALLERY)
        .map(|g| FxKind::in_group(*g).count())
        .sum();
    assert_eq!(grouped, FxKind::ALL.len());
}

#[test]
fn settings_are_saved_by_kind_name_and_survive_a_round_trip() {
    for &kind in FxKind::ALL {
        let fx = Fx::new(kind);
        let text = serde_json::to_string(&Filter::Fx(fx)).unwrap();
        assert!(text.contains(&format!("{kind:?}")), "{text}");
        let back: Filter = serde_json::from_str(&text).unwrap();
        assert_eq!(back, Filter::Fx(fx));
    }
}

#[test]
fn a_selection_limits_a_table_filter() {
    use photogon_core::select::{self, SelectOp};
    let mut d = scene();
    let id = d.active.unwrap();
    let before = d.layer(id).unwrap().pixels.get8(40, 30);
    let shape = select::rectangle(IRect::new(0, 0, 10, 10), d.canvas());
    select::apply(&mut d, shape, SelectOp::Replace, 0.0);
    filter::apply_to_layer(&mut d, id, Filter::Fx(Fx::new(FxKind::SmartBlur)));
    assert_eq!(d.layer(id).unwrap().pixels.get8(40, 30), before);
}
