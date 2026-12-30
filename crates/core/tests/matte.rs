//! The sums behind the Select and Mask workspace.

use photogon_core::segment::{Fit, Image, Refine, decontaminate, fit};

const W: usize = 640;
const H: usize = 420;
const SUBJECT: [f32; 3] = [0.55, 0.3, 0.12];
const SKY: [f32; 3] = [0.35, 0.6, 0.95];

/// A brown block on blue, with one-pixel strands sticking out of its right
/// side at half strength, every sixth row.
fn hairy() -> (Image, Vec<f32>) {
    let mut truth = vec![0.0; W * H];
    for y in 0..H {
        for x in 0..W {
            truth[y * W + x] = if (160..320).contains(&x) && (90..330).contains(&y) {
                1.0
            } else if (320..370).contains(&x) && (90..330).contains(&y) && y % 6 == 0 {
                0.6
            } else {
                0.0
            };
        }
    }
    let px = truth
        .iter()
        .map(|&a| [0, 1, 2].map(|c| SUBJECT[c] * a + SKY[c] * (1.0 - a)))
        .collect();
    (Image::new(W, H, px), truth)
}

/// The block by itself, without its strands.
fn block() -> Vec<u8> {
    (0..W * H)
        .map(|i| {
            let (x, y) = (i % W, i / W);
            let inside = (160..320).contains(&x) && (90..330).contains(&y);
            if inside { 255 } else { 0 }
        })
        .collect()
}

fn at(mask: &[u8], x: usize, y: usize) -> i32 {
    i32::from(mask[y * W + x])
}

#[test]
fn the_refine_edge_brush_finds_strands_the_selection_missed() {
    let (image, _) = hairy();
    let mut brushed = vec![0u8; W * H];
    for y in 100..320 {
        brushed[y * W + 312..y * W + 375].fill(255);
    }
    let none = fit(&image, &block(), &vec![0; W * H], Fit::default());
    assert_eq!(at(&none.mask, 350, 204), 0, "left alone without the brush");
    let found = fit(&image, &block(), &brushed, Fit::default());
    let strand = at(&found.mask, 350, 204);
    assert!((120..=200).contains(&strand), "a strand of 60%: {strand}");
    assert!(at(&found.mask, 350, 207) < 12, "the sky between strands");
    assert_eq!(at(&found.mask, 240, 200), 255, "the block stays whole");
    assert_eq!(at(&found.mask, 350, 60), 0, "nothing beyond the brush");
    assert_eq!(found.band[204 * W + 350], 255);
    assert_eq!(found.band[60 * W + 350], 0);
}

#[test]
fn a_subject_the_color_of_its_background_is_left_as_it_was() {
    let image = Image::new(W, H, vec![SKY; W * H]);
    let mut brushed = vec![0u8; W * H];
    for y in 100..320 {
        brushed[y * W + 300..y * W + 340].fill(255);
    }
    let found = fit(&image, &block(), &brushed, Fit::default());
    assert!(at(&found.mask, 330, 200) < 40);
    assert!(at(&found.mask, 305, 200) > 215);
}

#[test]
fn smart_radius_narrows_the_band_along_a_crisp_edge_only() {
    // A crisp left side and a right side that fades over 40 pixels.
    let px = (0..W * H)
        .map(|i| {
            let x = (i % W) as f32;
            let a = ((x - 159.5).clamp(0.0, 1.0)).min(((340.0 - x) / 40.0).clamp(0.0, 1.0));
            [a, a, a]
        })
        .collect();
    let image = Image::new(W, H, px);
    let edge = Refine {
        radius: 20.0,
        ..Refine::default()
    };
    let width =
        |band: &[u8], from: usize, to: usize| (from..to).filter(|x| band[200 * W + x] != 0).count();
    let wide = fit(
        &image,
        &block(),
        &vec![0; W * H],
        Fit { edge, smart: false },
    );
    let smart = fit(&image, &block(), &vec![0; W * H], Fit { edge, smart: true });
    assert!(width(&wide.band, 120, 200) >= 38);
    assert!(width(&smart.band, 120, 200) <= 14, "the crisp side");
    assert!(width(&smart.band, 280, 360) >= 24, "the soft side");
}

#[test]
fn decontaminating_takes_the_background_color_out_of_the_edge() {
    // The edge column is half subject and half sky.
    let mix = |c: usize| (SUBJECT[c] + SKY[c]) / 2.0;
    let mut px = vec![[SKY[0], SKY[1], SKY[2], 1.0]; W * H];
    let mut mask = vec![0u8; W * H];
    for y in 0..H {
        for x in 0..300 {
            px[y * W + x] = [SUBJECT[0], SUBJECT[1], SUBJECT[2], 1.0];
            mask[y * W + x] = 255;
        }
        px[y * W + 300] = [mix(0), mix(1), mix(2), 1.0];
        mask[y * W + 300] = 127;
    }
    let before = px.clone();
    decontaminate(&mut px, &mask, W, H, 1.0);
    let edge = px[200 * W + 300];
    for c in 0..3 {
        assert!((edge[c] - SUBJECT[c]).abs() < 0.02, "{edge:?}");
    }
    assert_eq!(px[200 * W + 299], before[200 * W + 299]);
    assert_eq!(px[200 * W + 400], before[200 * W + 400], "unselected");
    let mut half = before.clone();
    decontaminate(&mut half, &mask, W, H, 0.5);
    let edge = half[200 * W + 300];
    assert!((edge[2] - (mix(2) + SUBJECT[2]) / 2.0).abs() < 0.02);
}
