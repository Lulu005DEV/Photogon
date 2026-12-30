//! 0.3 Phase 18.8: Blur Gallery, Lens Blur, Lighting Effects and Displace.

#![allow(clippy::unwrap_used)]

use photogon_core::doc::SmartWork;
use photogon_core::filter::window::*;
use photogon_core::{Document, IRect, LayerId, Rgba8};

const W: i32 = 240;
const H: i32 = 160;

fn picture(f: impl Fn(i32, i32) -> Rgba8) -> (Document, LayerId) {
    let mut doc = Document::new(W as u32, H as u32, Some([255; 4]));
    let px: Vec<Rgba8> = (0..W * H).map(|i| f(i % W, i / W)).collect();
    let canvas = doc.canvas();
    let id = doc.active.unwrap();
    doc.layer_mut(id).unwrap().write_canvas8(canvas, &px);
    (doc, id)
}

fn checks() -> (Document, LayerId) {
    picture(|x, y| {
        let v = if (x / 4 + y / 4) % 2 == 0 { 40 } else { 220 };
        [v, v, v, 255]
    })
}

fn after(doc: &Document, id: LayerId, work: &Large) -> Vec<Rgba8> {
    let mut doc = doc.clone();
    assert!(doc.apply_work(id, &SmartWork::from(work.clone())));
    let canvas = doc.canvas();
    doc.layer(id).unwrap().read_canvas8(canvas)
}

/// How much the checks still stand out round a place.
fn contrast(px: &[Rgba8], x: i32, y: i32) -> u8 {
    let near = (-5..=5).flat_map(|j| (-5..=5).map(move |i| (x + i, y + j)));
    let all: Vec<u8> = near
        .filter(|(x, y)| (0..W).contains(x) && (0..H).contains(y))
        .map(|(x, y)| px[(y * W + x) as usize][0])
        .collect();
    all.iter().max().unwrap() - all.iter().min().unwrap()
}

#[test]
fn several_irises_and_pins_work_together() {
    let (doc, id) = checks();
    let iris = |x: f32| Iris {
        at: (x, 80.0),
        radius: (40.0, 40.0),
        angle: 0.0,
        square: 0.0,
        inner: 0.6,
        blur: 12.0,
    };
    let mut work = Blurs {
        irises: vec![iris(60.0), iris(180.0)],
        ..Blurs::default()
    };
    let px = after(&doc, id, &Large::BlurGallery(work.clone()));
    assert!(contrast(&px, 60, 80) > 170 && contrast(&px, 180, 80) > 170);
    assert!(contrast(&px, 120, 80) < 60, "{}", contrast(&px, 120, 80));
    // Switched off, the pins of Field Blur say what happens.
    work.used.iris = false;
    work.fields = vec![
        Field {
            at: (20.0, 80.0),
            blur: 0.0,
        },
        Field {
            at: (220.0, 80.0),
            blur: 14.0,
        },
    ];
    let px = after(&doc, id, &Large::BlurGallery(work));
    assert!(contrast(&px, 20, 80) > 170);
    assert!(contrast(&px, 220, 80) < 40);
}

#[test]
fn a_tilted_band_stays_sharp_and_noise_comes_back_only_beside_it() {
    let (doc, id) = picture(|_, _| [128, 128, 128, 255]);
    let mut work = Blurs {
        tilts: vec![Tilt {
            at: (120.0, 80.0),
            angle: 0.0,
            band: 20.0,
            full: 40.0,
            blur: 10.0,
        }],
        ..Blurs::default()
    };
    work.noise = Noise {
        on: true,
        amount: 0.5,
        ..Noise::default()
    };
    let px = after(&doc, id, &Large::BlurGallery(work));
    assert_eq!(contrast(&px, 120, 80), 0);
    assert!(contrast(&px, 120, 15) > 12, "{}", contrast(&px, 120, 15));
}

#[test]
fn a_path_blurs_along_itself_and_a_spin_round_its_middle() {
    // Stripes that a movement sideways wipes out, and one down does not.
    let stripes = |x: i32, _: i32| {
        let v = if x / 4 % 2 == 0 { 40 } else { 220 };
        [v, v, v, 255]
    };
    let (doc, id) = picture(stripes);
    let track = |to: (f32, f32)| Blurs {
        paths: vec![Track {
            points: vec![(120.0, 80.0), to],
            speed: (30.0, 30.0),
            taper: 0.0,
            centered: true,
        }],
        ..Blurs::default()
    };
    let side = after(&doc, id, &Large::BlurGallery(track((200.0, 80.0))));
    let down = after(&doc, id, &Large::BlurGallery(track((120.0, 140.0))));
    assert!(
        contrast(&side, 100, 60) < 50,
        "{}",
        contrast(&side, 100, 60)
    );
    assert!(contrast(&down, 100, 60) > 170);

    let spin = Blurs {
        spins: vec![Spin {
            at: (120.0, 80.0),
            radius: (60.0, 60.0),
            angle: 0.0,
            inner: 0.8,
            turn: 0.8,
        }],
        ..Blurs::default()
    };
    let px = after(&doc, id, &Large::BlurGallery(spin));
    // Beside the middle the turn runs along the stripes, above it across.
    assert!(contrast(&px, 80, 80) > 120, "{}", contrast(&px, 80, 80));
    assert!(contrast(&px, 120, 40) < 90, "{}", contrast(&px, 120, 40));
    assert_eq!(px[10], stripes(10, 0), "outside nothing changes");
}

#[test]
fn a_depth_map_says_where_the_lens_blurs() {
    let (doc, id) = checks();
    // Near on the left, far on the right.
    let ramp = (0..W * H).map(|i| (i % W * 255 / (W - 1)) as u8).collect();
    let mut lens = LensBlur {
        radius: 14.0,
        depth: Sheet::new(W as u32, H as u32, 1, ramp),
        ..LensBlur::default()
    };
    let px = after(&doc, id, &Large::LensBlur(lens.clone()));
    assert!(contrast(&px, 6, 80) > 160 && contrast(&px, 230, 80) < 40);
    lens.focus = 255.0;
    let px = after(&doc, id, &Large::LensBlur(lens.clone()));
    assert!(contrast(&px, 6, 80) < 40 && contrast(&px, 233, 80) > 160);
    lens.invert = true;
    let px = after(&doc, id, &Large::LensBlur(lens.clone()));
    assert!(contrast(&px, 6, 80) > 160);
    // It is kept in a file with its map.
    let work = SmartWork::from(Large::LensBlur(lens));
    let text = serde_json::to_string(&work).unwrap();
    assert!(text.len() < 20_000, "{}", text.len());
    assert_eq!(serde_json::from_str::<SmartWork>(&text).unwrap(), work);
}

fn light(kind: LightKind, x: f32, color: [f32; 3]) -> Light {
    Light {
        kind,
        on: true,
        color,
        intensity: 0.6,
        at: (x, 80.0),
        height: 60.0,
        aim: (x, 80.0),
        size: 30.0,
        hotspot: 0.5,
    }
}

#[test]
fn two_lights_add_up_and_bumps_catch_them() {
    let (doc, id) = picture(|_, _| [200, 200, 200, 255]);
    let mut work = Lights {
        lights: vec![
            light(LightKind::Spot, 60.0, [1.0, 0.0, 0.0]),
            light(LightKind::Spot, 180.0, [0.0, 0.0, 1.0]),
        ],
        ambience: 0.1,
        ..Lights::default()
    };
    let px = after(&doc, id, &Large::Lighting(work.clone()));
    let at = |px: &[Rgba8], x: i32, y: i32| px[(y * W + x) as usize];
    let (red, blue, dark) = (at(&px, 60, 80), at(&px, 180, 80), at(&px, 120, 80));
    assert!(red[0] > 150 && red[2] < 60, "{red:?}");
    assert!(blue[2] > 150 && blue[0] < 60, "{blue:?}");
    assert!(dark[0] < 60 && dark[2] < 60, "{dark:?}");
    // One that is off adds nothing.
    work.lights[0].on = false;
    let px = after(&doc, id, &Large::Lighting(work.clone()));
    assert!(at(&px, 60, 80)[0] < 60);
    // From the left, a ridge is bright on its left side.
    work.lights = vec![Light {
        at: (0.0, 80.0),
        aim: (60.0, 80.0),
        ..light(LightKind::Infinite, 0.0, [1.0; 3])
    }];
    let ridge = (0..W * H).map(|i| 255 - ((i % W - 120).abs() * 6).min(255) as u8);
    work.texture = Texture::Map(Sheet::new(W as u32, H as u32, 1, ridge.collect()).unwrap());
    work.height = 1.0;
    let px = after(&doc, id, &Large::Lighting(work));
    let (left, right) = (at(&px, 100, 80)[0], at(&px, 140, 80)[0]);
    assert!(left > right + 20, "{left} {right}");
}

#[test]
fn on_a_smart_object_they_can_be_set_again() {
    let (mut doc, id) = checks();
    let id = doc.convert_all_to_smart(&[id]).unwrap();
    let lens = Large::LensBlur(LensBlur::default());
    assert!(doc.apply_work(id, &SmartWork::from(lens)));
    let canvas = IRect::new(0, 0, W, H);
    let px = doc.layer(id).unwrap().read_canvas8(canvas);
    assert!(contrast(&px, 120, 80) < 40);
    doc.edit_smart_filters(id, |list| list[0].enabled = false);
    let px = doc.layer(id).unwrap().read_canvas8(canvas);
    assert!(contrast(&px, 120, 80) > 170);
}
