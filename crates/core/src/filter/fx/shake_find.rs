//! Finding a straight-line shake.
//!
//! A blur along a line cuts even gaps into the spectrum, which show in the
//! picture's cepstrum as a dip as far from the middle as the line is long.
//! One place can have a dip of its own from a fence or a wall, so several are
//! added up. Only what is much deeper than all else counts.

use rayon::prelude::*;

use super::shake::LONGEST;
use super::util::luma;
use crate::filter::{Image, fourier};
use crate::geom::IRect;

/// Side of the pieces of the picture the shake is looked for in, and the most
/// of them in a row.
const SIDE: usize = 256;
const ACROSS: usize = 3;
/// A shake's dip is this many times deeper than usual. (In photos made to
/// blur 9 to 24 pixels long it was 7.6 times or more, and in the photos
/// themselves 5.1 times at most.)
const DEEP: f32 = 6.3;
/// Pictures that were enlarged have dips closer to the middle than this.
const SHORTEST: f64 = 7.0;

/// The pieces' left and top corners.
fn corners(image: &Image) -> Vec<(usize, usize)> {
    let along = |all: usize| -> Vec<usize> {
        let room = all - SIDE;
        let n = (all / SIDE).clamp(1, ACROSS);
        let at = |i: usize| match n {
            1 => room / 2,
            _ => room * i / (n - 1),
        };
        (0..n).map(at).collect()
    };
    let (xs, ys) = (along(image.width), along(image.height));
    ys.iter()
        .flat_map(|y| xs.iter().map(move |x| (*x, *y)))
        .collect()
}

fn piece(image: &Image, (left, top): (usize, usize)) -> Image {
    let row = |y: usize| &image.data[(top + y) * image.width + left..][..SIDE];
    Image {
        rect: IRect::new(left as i32, top as i32, SIDE as i32, SIDE as i32),
        width: SIDE,
        height: SIDE,
        open: image.open,
        data: (0..SIDE).flat_map(row).copied().collect(),
    }
}

/// The logarithm of the spectrum, as a picture of its own turned into one.
fn cepstrum(image: &Image) -> Vec<f32> {
    let window = |i: usize| {
        let t = std::f32::consts::TAU * (i as f32 + 0.5) / SIDE as f32;
        0.5 - 0.5 * t.cos()
    };
    let light: Vec<f32> = image.data.iter().map(|p| luma(*p)).collect();
    let mean = light.iter().sum::<f32>() / light.len() as f32;
    let one = |(i, v): (usize, &f32)| ((v - mean) * window(i % SIDE) * window(i / SIDE), 0.0);
    let mut a: Vec<(f32, f32)> = light.iter().enumerate().map(one).collect();
    fourier::square(&mut a, SIDE, false);
    for v in &mut a {
        *v = ((v.0 * v.0 + v.1 * v.1 + 1e-6).ln(), 0.0);
    }
    fourier::square(&mut a, SIDE, true);
    a.into_iter().map(|v| v.0).collect()
}

/// The deepest dip, as a step to the right and down, if it stands out.
fn dip(all: &[f32]) -> Option<(f32, f32)> {
    let at = |x: i32, y: i32| {
        let wrap = |v: i32| v.rem_euclid(SIDE as i32) as usize;
        all[wrap(y) * SIDE + wrap(x)]
    };
    // Over a small neighborhood, so that one odd value does not win.
    let near = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)];
    let calm = |x: i32, y: i32| near.iter().map(|(a, b)| at(x + a, y + b)).sum::<f32>() / 5.0;
    let mut found: Vec<(f32, i32, i32)> = Vec::new();
    // The half with y down to 0 is enough: the other mirrors it.
    for y in 0..=LONGEST {
        for x in -LONGEST..=LONGEST {
            let far = f64::from(x).hypot(f64::from(y));
            if (4.0..=f64::from(LONGEST)).contains(&far) && (y > 0 || x > 0) {
                found.push((calm(x, y), x, y));
            }
        }
    }
    let n = found.len() as f32;
    let mean = found.iter().map(|f| f.0).sum::<f32>() / n;
    let spread = (found.iter().map(|f| (f.0 - mean).powi(2)).sum::<f32>() / n).sqrt();
    let long = |f: &(f32, i32, i32)| f64::from(f.1).hypot(f64::from(f.2)) >= SHORTEST;
    let (least, x, y) = found
        .into_iter()
        .filter(long)
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    if least > mean - DEEP * spread {
        return None;
    }
    // Its middle, between the pixels.
    let (mut sum, mut all) = ((0.0f32, 0.0f32), 0.0f32);
    for (dx, dy) in (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (dx, dy))) {
        let much = ((mean - calm(x + dx, y + dy)) / (mean - least) - 0.5).max(0.0);
        sum = (sum.0 + dx as f32 * much, sum.1 + dy as f32 * much);
        all += much;
    }
    Some((x as f32 + sum.0 / all, y as f32 + sum.1 / all))
}

/// Length in pixels and direction in degrees of a straight blur, or `None` if
/// there is none.
pub fn find(image: &Image) -> Option<(f32, f32)> {
    if image.width < SIDE || image.height < SIDE {
        return None;
    }
    let pieces: Vec<Image> = corners(image)
        .into_iter()
        .map(|c| piece(image, c))
        .collect();
    let each: Vec<Vec<f32>> = pieces.par_iter().map(cepstrum).collect();
    let mut all = vec![0.0f32; SIDE * SIDE];
    for one in each {
        all.iter_mut().zip(one).for_each(|(a, v)| *a += v);
    }
    let (x, y) = dip(&all)?;
    Some((x.hypot(y), (-y).atan2(x).to_degrees()))
}
