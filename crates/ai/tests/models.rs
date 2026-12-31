//! The models at work. They only run where the files are: set
//! `PHOTOGON_MODELS_DIR` to the folder and add `--ignored`.

#![allow(clippy::unwrap_used)]

use photogon_ai::click::Hint;
use photogon_ai::{Kit, Map, Picture, Store, sky};

fn kit() -> Kit {
    let dir = std::env::var_os("PHOTOGON_MODELS_DIR").unwrap();
    Kit::new(Store::new(dir))
}

/// A dark ball with a light spot over a light ground, under a blue sky.
fn ball(w: usize, h: usize) -> Picture {
    let color = |i: usize| {
        let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
        let (dx, dy) = ((x - 0.5) * w as f32 / h as f32, y - 0.6);
        let shine = (1.0 - (dx + 0.08).hypot(dy + 0.08) * 5.0).max(0.0);
        if dx.hypot(dy) < 0.22 {
            [0.5 + shine * 0.5, 0.08 + shine * 0.5, 0.05 + shine * 0.5]
        } else if y < 0.45 {
            [0.35 + y * 0.6, 0.55 + y * 0.5, 0.9]
        } else {
            let grain = ((i * 7919) % 97) as f32 / 97.0 * 0.06;
            [0.62 + grain, 0.56 + grain, 0.42 + grain]
        }
    };
    Picture {
        w,
        h,
        rgb: (0..w * h).map(color).collect(),
    }
}

fn is_ball(m: &Map) {
    let at = |x: f32, y: f32| m.data[(y * m.h as f32) as usize * m.w + (x * m.w as f32) as usize];
    assert!(at(0.5, 0.6) > 0.8 && at(0.42, 0.55) > 0.8);
    assert!(at(0.1, 0.1) < 0.2 && at(0.9, 0.9) < 0.2 && at(0.5, 0.2) < 0.2);
}

#[test]
#[ignore = "needs the downloaded models"]
fn the_subject_an_object_and_the_sky_are_found() {
    let kit = kit();
    let p = ball(900, 600);
    is_ball(&kit.subject().unwrap().find(&p).unwrap());
    let click = kit.click().unwrap();
    let seen = click.look(&p).unwrap();
    let all = click.all(&seen, &[Hint::On(450.0, 360.0)]).unwrap();
    let surest = all.iter().max_by(|a, b| a.sure.total_cmp(&b.sure));
    is_ball(&surest.unwrap().map);
    // A close box, a loose one and one round the whole picture.
    for r in [
        [290.0, 210.0, 610.0, 510.0],
        [200.0, 120.0, 700.0, 590.0],
        [5.0, 5.0, 895.0, 595.0],
    ] {
        is_ball(&click.in_box(&seen, r, None).unwrap().map);
    }
    let sky = sky::find(&click, &seen, &p).unwrap().unwrap();
    assert!(sky.data[60 * 900 + 450] > 0.8 && sky.data[560 * 900 + 100] < 0.2);
}

#[test]
#[ignore = "needs the downloaded models"]
fn stripes_go_on_behind_a_hole() {
    let n = photogon_ai::fill::SIDE;
    let light = |i: usize| {
        if (i % n / 32).is_multiple_of(2) {
            0.8
        } else {
            0.3
        }
    };
    let whole = Picture {
        w: n,
        h: n,
        rgb: (0..n * n).map(|i| [light(i); 3]).collect(),
    };
    let inside = |i: usize| (200..300).contains(&(i % n)) && (200..300).contains(&(i / n));
    let mut torn = whole.clone();
    (0..n * n)
        .filter(|i| inside(*i))
        .for_each(|i| torn.rgb[i] = [0.0, 1.0, 0.0]);
    let hole = Map {
        w: n,
        h: n,
        data: (0..n * n).map(|i| f32::from(inside(i))).collect(),
    };
    let done = kit().fill().unwrap().square(&torn, &hole).unwrap();
    let off = (0..n * n).filter(|i| inside(*i));
    let off: f32 = off.map(|i| (done.rgb[i][1] - whole.rgb[i][1]).abs()).sum();
    assert!(off / 10_000.0 < 0.08, "{}", off / 10_000.0);
}
