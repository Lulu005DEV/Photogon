//! Healing modes, spot healing types and the Patch choices.

#![allow(clippy::unwrap_used)]

use photogon_core::blend::BlendMode;
use photogon_core::fill::Builtin;
use photogon_core::paint::{
    CloneSource, HealMode, Onto, PatchHow, PatchMode, SampleFrom, Scope, SpotType, heal_onto,
    patch_with, spot_heal,
};
use photogon_core::{Document, IRect, Layer, LayerId, Plane};

fn noise(x: i32, y: i32) -> i32 {
    let h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h >> 16) % 25) as i32 - 12
}

fn picture(f: impl Fn(i32, i32) -> [u8; 4]) -> (Document, LayerId) {
    let mut doc = Document::new(640, 420, None);
    let layer = Layer::raster(doc.allocate_id(), "Picture");
    let id = doc.insert_top(layer);
    doc.active = Some(id);
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..420 {
        for x in 0..640 {
            layer.pixels.set8(x, y, f(x, y));
        }
    }
    (doc, id)
}

fn grey(v: i32) -> [u8; 4] {
    let v = v.clamp(0, 255) as u8;
    [v, v, v, 255]
}

fn disc(x: i32, y: i32, r: i32) -> Plane<u8> {
    let rect = IRect::new(x - r, y - r, 2 * r + 1, 2 * r + 1);
    let data: Vec<u8> = (0..rect.area() as i32)
        .map(|i| {
            let (dx, dy) = (i % rect.w - r, i / rect.w - r);
            if dx * dx + dy * dy <= r * r { 255 } else { 0 }
        })
        .collect();
    Plane::from_rect(rect, &data, 0)
}

fn px(doc: &Document, id: LayerId, x: i32, y: i32) -> [u8; 4] {
    doc.layer(id).unwrap().pixels.get8(x, y)
}

/// Mean and spread of the red channel within `r` of a point.
fn stats(doc: &Document, id: LayerId, x: i32, y: i32, r: i32) -> (f32, f32) {
    let seen: Vec<f32> = (0..(2 * r + 1).pow(2))
        .map(|i| (x - r + i % (2 * r + 1), y - r + i / (2 * r + 1)))
        .map(|(x, y)| f32::from(px(doc, id, x, y)[0]))
        .collect();
    let mean = seen.iter().sum::<f32>() / seen.len() as f32;
    let var = seen.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / seen.len() as f32;
    (mean, var.sqrt())
}

#[test]
fn healing_onto_an_empty_layer_matches_the_tones_it_sees_below() {
    let (mut doc, _) = picture(|x, _| grey(60 + x / 4));
    let layer = Layer::raster(doc.allocate_id(), "Repairs");
    let top = doc.insert_top(layer);
    let scope = Scope {
        from: SampleFrom::Below,
        no_adjustments: false,
    };
    let view = scope.picture(&doc, top).unwrap();
    let source = CloneSource::image(&view, (-300, 0));
    let onto = Onto::plain(1.0).seeing(Some(&view));
    assert!(heal_onto(
        &mut doc,
        top,
        &disc(500, 200, 30),
        &source,
        onto,
        false
    ));
    // The source is 75 darker; the healed spot must have the tone around it.
    let v = i32::from(px(&doc, top, 500, 200)[0]);
    assert!((v - 185).abs() <= 3, "{v}");
    assert_eq!(px(&doc, top, 560, 200)[3], 0, "only the spot was painted");
}

#[test]
fn darken_and_replace_change_how_healed_pixels_land() {
    let spots = |x: i32, y: i32| {
        if (x + y) % 7 == 0 {
            grey(90)
        } else {
            grey(150)
        }
    };
    let (doc, id) = picture(spots);
    let source = CloneSource::layer(&doc, id, (-103, 0)).unwrap();
    let mut half = disc(400, 200, 25);
    half.update_rect(IRect::new(370, 170, 60, 60), |_, _, v| v / 2);
    let healed = |mode| {
        let mut d = doc.clone();
        let onto = Onto {
            mode,
            ..Onto::default()
        };
        heal_onto(&mut d, id, &half, &source, onto, false);
        d
    };
    let dark = healed(HealMode::Blend(BlendMode::Darken));
    let lighter = (380..420).any(|x| px(&dark, id, x, 200)[0] > px(&doc, id, x, 200)[0]);
    assert!(!lighter, "Darken never lightens");
    // Half coverage averages the two textures; Replace keeps full contrast.
    let (_, normal) = stats(&healed(HealMode::default()), id, 400, 200, 12);
    let (_, replace) = stats(&healed(HealMode::Replace), id, 400, 200, 12);
    assert!(replace > normal + 2.0, "{replace} against {normal}");
}

#[test]
fn each_spot_type_takes_the_blemish_away_and_keeps_the_grain() {
    let clean = |x: i32, y: i32| 120 + x / 16 + noise(x, y);
    let blemish = |x: i32, y: i32| (x - 320).pow(2) + (y - 200).pow(2) < 144;
    let (doc, id) = picture(|x, y| {
        if blemish(x, y) {
            grey(10)
        } else {
            grey(clean(x, y))
        }
    });
    for (kind, name) in SpotType::ALL {
        let mut d = doc.clone();
        assert!(spot_heal(
            &mut d,
            id,
            &disc(320, 200, 16),
            kind,
            Onto::default()
        ));
        let (mean, spread) = stats(&d, id, 320, 200, 9);
        assert!((mean - 140.0).abs() < 6.0, "{name}: tone {mean}");
        assert!(spread > 3.5, "{name}: grain {spread}");
        assert_eq!(px(&d, id, 360, 200), px(&doc, id, 360, 200), "{name}");
    }
}

#[test]
fn a_transparent_patch_brings_the_detail_and_leaves_the_background() {
    // A dark ring on light grey at the left; a horizontal ramp at the right.
    let (doc, id) = picture(|x, y| {
        let r = (((x - 150).pow(2) + (y - 200).pow(2)) as f32).sqrt();
        match x {
            _ if x < 320 && (12.0..18.0).contains(&r) => grey(60),
            _ if x < 320 => grey(200),
            _ => grey(100 + (y - 200) / 2),
        }
    });
    let mut d = doc.clone();
    let how = PatchHow {
        transparent: true,
        ..PatchHow::default()
    };
    let area = disc(480, 200, 40);
    assert!(patch_with(&mut d, id, &area, (-330, 0), how, 1.0));
    let ring = px(&d, id, 480 + 15, 200)[0];
    assert!(ring < 40, "the ring came over: {ring}");
    let (above, below) = (px(&d, id, 480, 170)[0], px(&d, id, 480, 230)[0]);
    assert!(
        (83..=87).contains(&above) && (113..=117).contains(&below),
        "{above} {below}"
    );
}

#[test]
fn a_content_aware_patch_mends_a_seam_that_does_not_line_up() {
    // Stripes: a patch moved by half a stripe breaks every one of them.
    let (doc, id) = picture(|x, _| if x / 8 % 2 == 0 { grey(60) } else { grey(190) });
    let area = disc(320, 200, 30);
    let broken = |d: &Document| {
        (290..350)
            .filter(|&x| px(d, id, x, 172)[0].abs_diff(px(&doc, id, x, 172)[0]) > 60)
            .count()
    };
    let run = |content_aware| {
        let mut d = doc.clone();
        let how = PatchHow {
            mode: PatchMode::Source,
            content_aware,
            ..PatchHow::default()
        };
        assert!(patch_with(&mut d, id, &area, (100, 0), how, 1.0));
        d
    };
    let (plain, aware) = (broken(&run(false)), broken(&run(true)));
    assert!(aware < plain, "{aware} broken pixels against {plain}");
}

#[test]
fn a_pattern_can_fill_the_patched_area() {
    let (mut doc, id) = picture(|_, _| grey(140));
    let tile = Builtin::ALL[0].0.pattern();
    let source = CloneSource::pattern(tile, 100.0, (0, 0));
    let area = disc(320, 200, 40);
    assert!(photogon_core::paint::patch_pattern(
        &mut doc, id, &area, &source, false
    ));
    let (_, spread) = stats(&doc, id, 320, 200, 20);
    assert!(spread > 3.0, "a pattern shows: {spread}");
    assert_eq!(px(&doc, id, 320, 300), grey(140));
}

#[test]
fn a_patch_and_a_move_can_look_at_every_layer_and_paint_on_an_empty_one() {
    let spot = |x: i32, y: i32| (x - 320).pow(2) + (y - 200).pow(2) < 20 * 20;
    let (mut doc, below) = picture(|x, y| if spot(x, y) { grey(20) } else { grey(150) });
    let layer = Layer::raster(doc.allocate_id(), "Repairs");
    let top = doc.insert_top(layer);
    let area = disc(320, 200, 30);
    let how = PatchHow {
        content_aware: true,
        all_layers: true,
        ..PatchHow::default()
    };
    let mut patched = doc.clone();
    assert!(patch_with(&mut patched, top, &area, (150, 0), how, 1.0));
    let v = px(&patched, top, 320, 200);
    assert!(v[0].abs_diff(150) < 4 && v[3] == 255, "{v:?}");
    assert_eq!(px(&patched, below, 320, 200), grey(20));

    let (by, all) = ((120, 0), true);
    assert!(photogon_core::paint::content_move_with(
        &mut doc, top, &area, by, false, all
    ));
    assert_eq!(px(&doc, below, 320, 200), grey(20));
    let seen = photogon_core::composite::flatten(&doc);
    let at = |x: usize, y: usize| seen[y * doc.width as usize + x][0];
    assert!(at(440, 200) < 40, "it is there now: {}", at(440, 200));
    assert!(at(320, 200) > 130, "and not here: {}", at(320, 200));
}
