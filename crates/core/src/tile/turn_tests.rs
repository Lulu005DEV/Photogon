#![allow(clippy::unwrap_used)]

use super::*;

fn picture(r: IRect) -> Plane<[u8; 4]> {
    let px = |i: usize| {
        let (x, y) = (i as i32 % r.w, i as i32 / r.w);
        [
            x as u8,
            y as u8,
            (x / 256) as u8,
            if x % 7 == 3 { 0 } else { 255 },
        ]
    };
    let data: Vec<[u8; 4]> = (0..r.area()).map(px).collect();
    Plane::from_rect(r, &data, [0; 4])
}

#[test]
fn every_pixel_lands_where_the_map_says() {
    let r = IRect::new(-37, 200, 300, 171);
    let p = picture(r);
    let maps = [
        [0.0, 1.0, -1.0, 0.0, 171.0, 9.0],
        [0.0, -1.0, 1.0, 0.0, 0.0, 300.0],
        [-1.0, 0.0, 0.0, -1.0, 300.0, 171.0],
        [-1.0, 0.0, 0.0, 1.0, 12.0, 0.0],
        [1.0, 0.0, 0.0, -1.0, 5.0, 513.0],
        [0.0, 1.0, 1.0, 0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 1.0, -300.0, 77.0],
    ];
    for m in maps {
        let map = Affine::new(m);
        let q = p.turned(Whole::of(map).unwrap(), r);
        for (x, y) in (r.x..r.right()).flat_map(|x| (r.y..r.bottom()).map(move |y| (x, y))) {
            let at = map * kurbo::Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let (u, v) = (at.x.floor() as i32, at.y.floor() as i32);
            assert_eq!(q.get(u, v), p.get(x, y), "{m:?} {x} {y}");
        }
        let count = |p: &Plane<[u8; 4]>| {
            let all = p.content_bounds();
            p.read_rect(all).iter().filter(|v| **v != [0; 4]).count()
        };
        assert_eq!(count(&p), count(&q));
    }
}

#[test]
fn other_maps_need_real_resampling() {
    for m in [
        [1.0, 0.0, 0.0, 1.0, 0.5, 0.0],
        [1.0, 0.0, 0.1, 1.0, 0.0, 0.0],
        [2.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        [0.0, 1.0, 1.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    ] {
        assert_eq!(Whole::of(Affine::new(m)), None, "{m:?}");
    }
    let quarter = Affine::rotate(std::f64::consts::FRAC_PI_2);
    assert!(Whole::of(quarter).is_some());
}

#[test]
fn a_filled_plane_shares_its_whole_tiles() {
    let r = IRect::new(-10, 5, 1100, 700);
    let p = Plane::filled(r, 255u8, 0);
    let same = Plane::from_rect(r, &vec![255; r.area()], 0);
    let all = r.inflate(9);
    assert_eq!(p.read_rect(all), same.read_rect(all));
    assert_eq!(p.tile_count(), same.tile_count());
    let tile = |x, y| p.tile(TileCoord { x, y }).unwrap();
    assert!(tile(1, 1).same_as(tile(2, 1)));
}
