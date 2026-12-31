//! 0.3 Phase 20: CMYK pictures hold inks. What a tool does to the black sheet
//! must be what it does to a gray picture, and to the colors what it does to
//! an RGB one; black that is only black ink must stay that.

#![allow(clippy::unwrap_used)]

mod inks;

use inks::{all, filled, id};
use kurbo::Affine;
use photogon_core::filter::Filter;
use photogon_core::paint::{BrushSettings, Carry, Smear, Stroke, StrokeMode};
use photogon_core::select::{SelectOp, apply, rectangle};
use photogon_core::transform::{Quality, transform_layer};
use photogon_core::{Depth, Document, IRect};

/// Does the same to all three and compares the numbers.
fn alike(name: &str, depth: Depth, most: f32, work: impl FnMut(&mut Document)) {
    let [mut cmyk, mut rgb, mut gray] = filled(depth);
    let before = cmyk.active_layer().unwrap().read_whole(all());
    [&mut cmyk, &mut rgb, &mut gray].into_iter().for_each(work);
    let read = |d: &Document| d.active_layer().unwrap().read_whole(all());
    let (c, r, g) = (read(&cmyk), read(&rgb), read(&gray));
    assert_ne!(before, c, "{name} did something");
    for i in 0..c.len() {
        if c[i][3] <= 0.02 {
            continue;
        }
        let want = [r[i][0], r[i][1], r[i][2], r[i][3], g[i][0]];
        let off = (0..5)
            .map(|k| (c[i][k] - want[k]).abs())
            .fold(0.0, f32::max);
        assert!(off <= most, "{name} at {i}: {:?} is not {want:?}", c[i]);
    }
}

fn select(doc: &mut Document) {
    let canvas = doc.canvas();
    apply(
        doc,
        rectangle(IRect::new(8, 8, 30, 25), canvas),
        SelectOp::Replace,
        3.0,
    );
}

#[test]
fn filters_work_on_every_ink_alike() {
    for depth in [Depth::Eight, Depth::Sixteen] {
        let many = [
            Filter::GaussianBlur { radius: 2.5 },
            Filter::UnsharpMask {
                radius: 1.5,
                amount: 1.2,
                threshold: 0,
            },
            Filter::Median { radius: 2 },
            Filter::Mosaic { cell: 6 },
        ];
        for f in many {
            alike(&format!("{f:?}"), depth, 0.0, |doc| {
                select(doc);
                assert!(photogon_core::filter::apply_to_layer(doc, id(doc), f));
            });
        }
    }
}

#[test]
fn moving_erasing_and_smudging_carry_the_black_along() {
    let brush = BrushSettings {
        size: 14.0,
        ..BrushSettings::default()
    };
    alike("erase", Depth::Eight, 0.0, |doc| {
        let id = id(doc);
        let mut s = Stroke::begin(doc, id, StrokeMode::Erase, brush, (20.0, 20.0)).unwrap();
        s.line_to(doc, (40.0, 30.0));
    });
    alike("smudge", Depth::Eight, 0.0, |doc| {
        let (id, carry) = (id(doc), Carry::smudge(0.6));
        let mut s = Smear::begin(doc, id, brush, carry, None, (12.0, 12.0)).unwrap();
        s.line_to(doc, (40.0, 30.0));
    });
    alike("turn", Depth::Eight, 0.0, |doc| {
        let map = Affine::rotate_about(0.4, (30.0, 20.0));
        let mut fonts = photogon_core::text::FontLibrary::new(Vec::new());
        transform_layer(doc, id(doc), map, Quality::Automatic, &mut fonts);
    });
    alike("move selected", Depth::Eight, 0.0, |doc| {
        select(doc);
        let lifted = photogon_core::select::Floating::lift(doc, id(doc), false);
        *doc = lifted.unwrap().placed(doc, (9, 4)).unwrap();
    });
}
