//! What is only a few pixels wide at the rim of an object belongs to it too.

use photogon_core::segment::{Image, exact_object};

const W: usize = 420;
const H: usize = 360;
/// As coarse as a model sees a picture of about 1500 pixels.
const CELL: usize = 6;

type Rgb = [f32; 3];
const RED: Rgb = [0.93, 0.23, 0.29];
const WHITE: Rgb = [1.0, 0.95, 0.9];
const SKY: Rgb = [0.2, 0.52, 0.86];

/// A picture and how much of the object each pixel holds, from what is at a
/// point: a color of the object, or nothing.
fn seen(
    object: impl Fn(f32, f32) -> Option<Rgb>,
    around: impl Fn(usize) -> Rgb,
) -> (Image, Vec<f32>) {
    let mut px = Vec::with_capacity(W * H);
    let mut truth = Vec::with_capacity(W * H);
    for i in 0..W * H {
        let (mut sum, mut own) = ([0.0f32; 3], 0.0f32);
        for s in 0..16 {
            let x = (i % W) as f32 + ((s % 4) as f32 + 0.5) / 4.0;
            let y = (i / W) as f32 + ((s / 4) as f32 + 0.5) / 4.0;
            let here = object(x, y);
            own += f32::from(u8::from(here.is_some())) / 16.0;
            let color = here.unwrap_or_else(|| around(i));
            (0..3).for_each(|c| sum[c] += color[c] / 16.0);
        }
        px.push(sum);
        truth.push(own);
    }
    (Image::new(W, H, px), truth)
}

/// The object as a model would show it: on its coarse grid, and a little too
/// small.
fn rough(truth: &[f32]) -> Vec<f32> {
    let at = |x: usize, y: usize| truth[y.min(H - 1) * W + x.min(W - 1)];
    let cell = |i: usize| {
        let (x, y) = (i % W / CELL * CELL, i / W / CELL * CELL);
        let sum: f32 = (0..CELL * CELL)
            .map(|n| at(x + n % CELL, y + n / CELL))
            .sum();
        let all = (CELL * CELL) as f32;
        // A cell is on when nearly all of it is the object.
        if sum / all > 0.9 {
            1.0
        } else {
            sum / all * 0.5
        }
    };
    (0..W * H).map(cell).collect()
}

/// How many pixels of the object are missing, and how many are too many.
fn wrong(image: &Image, truth: &[f32]) -> (usize, usize) {
    let found = exact_object(image, &rough(truth), CELL as f32);
    let count = |is: &dyn Fn(f32, f32) -> bool| {
        let both = truth.iter().zip(&found);
        both.filter(|(t, f)| is(**t, **f)).count()
    };
    (
        count(&|t, f| t > 0.6 && f < 0.4),
        count(&|t, f| t < 0.4 && f > 0.6),
    )
}

/// An egg with stripes from top to bottom, as thin as a thread at its sides.
fn balloon(x: f32, y: f32) -> Option<Rgb> {
    let down = (y - 180.0) / 150.0;
    let half = 130.0 * (1.0 - down * down).max(0.0).sqrt();
    let across = (x - 210.0) / half.max(0.01);
    let turned = across.clamp(-1.0, 1.0).asin() / std::f32::consts::PI + 0.5;
    let stripe = (turned * 11.0).min(10.0) as usize;
    (across.abs() < 1.0).then_some(if stripe.is_multiple_of(2) { RED } else { WHITE })
}

#[test]
fn the_outer_stripes_of_a_balloon_are_found() {
    let (image, truth) = seen(balloon, |_| SKY);
    let (missing, more) = wrong(&image, &truth);
    // Of 61,000. Those are single pixels on the outline that hold two thirds of
    // the balloon, and nowhere two beside each other.
    assert!(
        missing <= 40 && more <= 12,
        "{missing} missing, {more} more"
    );
}

#[test]
fn an_outline_belongs_to_what_it_goes_around() {
    let sticker = |x: f32, y: f32| {
        let far = (x - 210.0).hypot(y - 180.0);
        (far < 120.0).then_some(if far < 115.0 {
            [1.0, 0.82, 0.25]
        } else {
            [0.1, 0.06, 0.13]
        })
    };
    let (image, truth) = seen(sticker, |_| SKY);
    let (missing, more) = wrong(&image, &truth);
    assert!(
        missing <= 12 && more <= 12,
        "{missing} missing, {more} more"
    );
}

#[test]
fn a_neighbor_of_another_color_stays_out() {
    // Beside the red box begins something green, with no gap.
    let box_ =
        |x: f32, y: f32| ((100.0..250.0).contains(&x) && (90.0..270.0).contains(&y)).then_some(RED);
    let around = |i: usize| match i % W {
        250.. => [0.2, 0.6, 0.3],
        _ => WHITE,
    };
    let (image, truth) = seen(box_, around);
    assert_eq!(wrong(&image, &truth), (0, 0));
}
