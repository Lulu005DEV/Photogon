//! What a filled hole looks like: as busy as what is around it, and with no
//! smear at an edge beside it.

#![allow(clippy::unwrap_used)]

use photogon_core::color::WHITE;
use photogon_core::paint::{Inpaint, inpaint};
use photogon_core::tile::Plane;
use photogon_core::{Document, LayerId};

/// A picture made by `colour(x, y)`.
fn picture(w: i32, h: i32, colour: impl Fn(i32, i32) -> [u8; 4]) -> (Document, LayerId) {
    let mut doc = Document::new(w as u32, h as u32, Some(WHITE));
    let id = doc.active.unwrap();
    let layer = doc.layer_mut(id).unwrap();
    for y in 0..h {
        for x in 0..w {
            layer.pixels.set8(x, y, colour(x, y));
        }
    }
    (doc, id)
}

fn hole(x0: i32, y0: i32, x1: i32, y1: i32) -> Plane<u8> {
    let mut plane = Plane::new(0u8);
    for y in y0..y1 {
        for x in x0..x1 {
            plane.set(x, y, 255);
        }
    }
    plane
}

fn grab(doc: &Document, id: LayerId) -> Vec<[u8; 4]> {
    let layer = doc.layer(id).unwrap();
    (0..doc.height as i32)
        .flat_map(|y| (0..doc.width as i32).map(move |x| (x, y)))
        .map(|(x, y)| layer.pixels.get8(x, y))
        .collect()
}

/// Coarse grain, always the same.
fn grain(x: i32, y: i32) -> i32 {
    let mut v = (x / 2).wrapping_mul(374_761_393) ^ (y / 2).wrapping_mul(668_265_263);
    v = (v ^ (v >> 13)).wrapping_mul(1_274_126_177);
    ((v ^ (v >> 16)) & 63) - 32
}

#[test]
fn a_hole_in_grass_stays_as_busy_as_the_grass() {
    let grass = |x: i32, y: i32| {
        let g = grain(x, y);
        [(90 + g) as u8, (120 + g) as u8, (60 + g / 2) as u8, 255]
    };
    for how in [Inpaint::SPOT, Inpaint::REMOVE] {
        let (mut doc, id) = picture(200, 160, grass);
        assert!(inpaint(&mut doc, id, &hole(70, 50, 130, 110), &how, 1.0));
        let px = grab(&doc, id);
        let step = |x: i32, y: i32| {
            let at = |x: i32| i32::from(px[(y * 200 + x) as usize][1]);
            f64::from((at(x + 2) - at(x)).abs())
        };
        let mean = |x0: i32, y0: i32| {
            let all = (y0..y0 + 40).flat_map(|y| (x0..x0 + 40).map(move |x| (x, y)));
            all.map(|(x, y)| step(x, y)).sum::<f64>() / 1600.0
        };
        let (inside, outside) = (mean(80, 60), mean(10, 60));
        assert!(inside > outside * 0.75, "{inside} beside {outside}");
    }
}

#[test]
fn an_edge_beside_the_hole_leaves_no_smear_in_it() {
    // A dark ball that the hole cuts into, on even ground.
    let ball = |x: i32, y: i32| (x - 100).pow(2) + (y - 60).pow(2) < 20 * 20;
    let ground = |x: i32, y: i32| match ball(x, y) {
        true => [20, 20, 20, 255],
        false => [(180 + x / 8) as u8, 190, 120, 255],
    };
    let (mut doc, id) = picture(200, 160, ground);
    // Its lower part, down to where there is ground only.
    assert!(inpaint(
        &mut doc,
        id,
        &hole(70, 66, 130, 120),
        &Inpaint::SPOT,
        1.0
    ));
    let px = grab(&doc, id);
    let between = |p: [u8; 4]| (45..170).contains(&p[0]);
    let smear = (0..200 * 160).filter(|&i| between(px[i])).count();
    assert!(smear < 150, "{smear}");
}
