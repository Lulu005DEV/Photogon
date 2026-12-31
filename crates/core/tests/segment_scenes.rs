//! Select Sky and Focus Area on scenes that a look at single colors gets wrong.

#![allow(clippy::unwrap_used)]

use photogon_core::segment::{Image, find_sky, fit_sky, focus_area};

fn image(w: usize, h: usize, f: impl Fn(usize, usize) -> [f32; 3]) -> Image {
    let px = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| f(x, y))
        .collect();
    Image::new(w, h, px)
}

#[test]
fn focus_area_takes_even_things_with_crisp_edges_whole() {
    // An even disc with a crisp edge before large soft waves.
    let on = |i: usize| {
        let (x, y) = ((i % 160) as f32 - 80.0, (i / 160) as f32 - 60.0);
        x.hypot(y) < 34.0
    };
    let picture = image(160, 120, |x, y| {
        let wave = (x as f32 / 9.0).sin() * (y as f32 / 11.0).cos();
        match on(y * 160 + x) {
            true => [0.9, 0.75, 0.2],
            false => [0.35 + wave * 0.2, 0.4 + wave * 0.2, 0.5],
        }
    });
    let mask = focus_area(&picture, 4.0, 3.0);
    let wrong = (0..mask.len()).filter(|&i| (mask[i] > 127) != on(i));
    assert!(wrong.count() < 120, "about half a pixel along the edge");
}

/// A sunset behind someone in a pale coat who stands on snow, 160 x 120. The
/// snow is as bright as the sky above the hills.
fn sunset(x: usize, y: usize) -> [f32; 3] {
    let coat = (70..90).contains(&x) && (30..115).contains(&y);
    let hills = 74 + (x / 7 % 3) * 2;
    if coat {
        let fold = if (x + y / 9).is_multiple_of(5) {
            0.12
        } else {
            0.0
        };
        [0.86 - fold, 0.86 - fold, 0.9 - fold]
    } else if y < hills {
        let t = y as f32 / 74.0;
        [0.25 + 0.7 * t, 0.2 + 0.45 * t, 0.5 - 0.15 * t]
    } else if y < hills + 6 {
        [0.12, 0.1, 0.16]
    } else {
        [0.95 - ((x * 7 + y * 3) % 5) as f32 * 0.02; 3]
    }
}

fn is_sunset_sky(i: usize) -> bool {
    let (x, y) = (i % 160, i / 160);
    let coat = (70..90).contains(&x) && y >= 30;
    y < 74 + (x / 7 % 3) * 2 && !coat
}

#[test]
fn a_sunset_is_a_sky_and_neither_people_nor_snow_are() {
    let mask = find_sky(&image(160, 120, sunset)).unwrap();
    let on = |i: usize| mask[i] > 0.5;
    let wrong = (0..mask.len()).filter(|&i| on(i) != is_sunset_sky(i));
    assert!(wrong.count() < 160, "a pixel along each column at most");
}

#[test]
fn what_a_model_saw_ends_where_the_sky_does() {
    // Roughly the sky, with a strip of the hills and a wide rim round the coat.
    let picture = image(160, 120, sunset);
    let seen: Vec<f32> = (0..160 * 120)
        .map(|i| {
            let (x, y) = (i % 160, i / 160);
            let near_coat = (66..94).contains(&x) && y >= 26;
            f32::from(u8::from(y < 80 && !near_coat))
        })
        .collect();
    let mask = fit_sky(&picture, &seen);
    let wrong = (0..mask.len()).filter(|&i| (mask[i] > 0.5) != is_sunset_sky(i));
    assert!(wrong.count() < 160);
    assert!(
        fit_sky(&picture, &[0.0; 160 * 120])
            .iter()
            .all(|v| *v < 0.5)
    );
}
