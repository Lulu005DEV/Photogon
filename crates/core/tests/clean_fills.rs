//! Clearing, filling, erasing and turning chosen things leaves nothing of them
//! behind either.
#![allow(clippy::unwrap_used)]

mod cuts;

use cuts::*;
use kurbo::Affine;
use photogon_core::paint::fill::{FloodSettings, Pour, PourHow, pour_with};
use photogon_core::paint::magic_erase;
use photogon_core::select::pixels;
use photogon_core::text::FontLibrary;
use photogon_core::transform::{Quality, free_transform_all};
use photogon_core::{Depth, IRect};

#[test]
fn a_thing_taken_from_a_clear_layer_leaves_it_clear() {
    for (way, choose) in ways() {
        let form = disc();
        let (mut doc, id) = painted(&form, None, Depth::Eight);
        choose(&mut doc, &form);
        assert!(pixels::clear(&mut doc, id));
        let left = stain(&doc, id, [0; 4], None);
        assert!(left <= 5, "{way}: {left}");
    }
}

#[test]
fn filling_and_erasing_with_a_click_leave_no_rim() {
    let form = disc();
    let at = (120, 120);
    let (mut doc, id) = painted(&form, Some([255; 3]), Depth::Eight);
    let how = PourHow {
        anti_alias: true,
        ..PourHow::default()
    };
    let white = Pour::Colour([255; 4]);
    assert!(pour_with(
        &mut doc,
        id,
        at,
        &white,
        how,
        FloodSettings::default()
    ));
    assert!(stain(&doc, id, [255; 4], None) <= 5);

    let (mut doc, id) = painted(&form, Some([255; 3]), Depth::Eight);
    wand(&mut doc, at);
    let chosen = doc.selection.clone().unwrap().read_rect(all());
    assert!(pixels::fill(&mut doc, id, [255; 4]));
    assert!(stain(&doc, id, [255; 4], None) <= 5);
    assert_eq!(doc.selection.unwrap().read_rect(all()), chosen);

    let (mut doc, id) = painted(&form, None, Depth::Eight);
    assert!(magic_erase(
        &mut doc,
        id,
        at,
        1.0,
        true,
        FloodSettings::default()
    ));
    assert!(stain(&doc, id, [0; 4], None) <= 5);
}

#[test]
fn clearing_the_background_leaves_the_thing_without_a_fringe() {
    let (mut doc, id) = painted(&disc(), Some([255; 3]), Depth::Eight);
    doc.layer_from_background("Layer 0").unwrap();
    wand(&mut doc, (5, 5));
    assert!(pixels::clear(&mut doc, id));
    let px = doc.layer(id).unwrap().read_canvas8(all());
    for (p, a) in px.iter().zip(disc()) {
        assert!((f32::from(p[3]) / 255.0 - a).abs() < 0.04, "{p:?} {a}");
        let far = (0..3).map(|c| p[c].abs_diff(RED[c])).max().unwrap();
        assert!(p[3] < 13 || far <= 6, "{p:?}");
    }
}

#[test]
fn turning_and_scaling_a_chosen_thing_leaves_nothing_either() {
    let map = Affine::translate((160.0, 20.0)) * Affine::rotate_about(0.5, (120.0, 130.0));
    for (way, choose) in ways() {
        let form = disc();
        let (mut doc, id) = painted(&form, Some([255; 3]), Depth::Eight);
        choose(&mut doc, &form);
        let mut fonts = FontLibrary::new(Vec::new());
        assert!(free_transform_all(
            &mut doc,
            &[id],
            map,
            Quality::Final,
            &mut fonts
        ));
        let there = IRect::new(215, 80, 130, 140);
        let left = stain(&doc, id, [255; 4], Some(there));
        assert!(left <= 5, "{way}: {left}");
        // And it is still red all over, without a pale ring inside.
        let px = doc.layer(id).unwrap().read_canvas8(all());
        let at = |x: i32, y: i32| px[(y * W + x) as usize];
        assert!((-55..=55).all(|d| at(280 + d, 150)[0] <= 104), "{way}");
    }
}
