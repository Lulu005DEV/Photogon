//! Tests for `Pixels`.

use super::*;

const RED: Px = [1.0, 0.0, 0.0, 1.0];

#[test]
fn every_depth_reads_back_what_was_written() {
    for depth in Depth::ALL {
        let mut p = Pixels::new(depth);
        let rect = IRect::new(250, 250, 12, 12);
        p.write_rect(rect, &vec![RED; rect.area()]);
        assert_eq!(p.depth(), depth);
        assert_eq!(p.get(255, 255), RED);
        assert_eq!(p.get(0, 0), [0.0; 4]);
        assert_eq!(p.alpha_bounds(), rect);
        assert_eq!(p.tile_count(), 4, "{depth:?}");
    }
}

#[test]
fn sixteen_bit_keeps_detail_that_eight_bit_loses() {
    let value = [0.5004, 0.2501, 0.1, 1.0];
    let mut deep = Pixels::new(Depth::Sixteen);
    let mut flat = Pixels::new(Depth::Eight);
    deep.set(3, 3, value);
    flat.set(3, 3, value);
    let err = |p: &Pixels| (p.get(3, 3)[0] - value[0]).abs();
    assert!(err(&deep) < 0.00002, "{}", err(&deep));
    assert!(err(&flat) > 0.0002, "{}", err(&flat));
}

#[test]
fn float_keeps_values_above_one_and_integers_clamp() {
    let mut hdr = Pixels::new(Depth::Float);
    hdr.set(1, 1, [8.0, 0.0, 0.0, 1.0]);
    assert_eq!(hdr.get(1, 1)[0], 8.0);
    let clamped = hdr.convert(Depth::Sixteen);
    assert_eq!(clamped.get(1, 1)[0], 1.0);
}

#[test]
fn converting_depth_keeps_the_picture_and_the_size_changes() {
    let mut p = Pixels::new(Depth::Eight);
    p.write_rect(IRect::new(0, 0, 4, 4), &vec![[0.2, 0.4, 0.6, 1.0]; 16]);
    let wide = p.convert(Depth::Sixteen);
    assert_eq!(wide.depth(), Depth::Sixteen);
    assert_eq!(wide.stored_bytes(), 2 * p.stored_bytes());
    let back = wide.convert(Depth::Eight);
    assert_eq!(
        back.read_rect(IRect::new(0, 0, 4, 4)),
        p.read_rect(IRect::new(0, 0, 4, 4))
    );
}

#[test]
fn unchanged_writes_leave_tiles_shared() {
    let mut p = Pixels::new(Depth::Sixteen);
    p.write_rect(IRect::new(0, 0, 8, 8), &vec![RED; 64]);
    let before = p.clone();
    p.write_rect(
        IRect::new(0, 0, 8, 8),
        &before.read_rect(IRect::new(0, 0, 8, 8)),
    );
    assert!(p.same_as(&before));
    assert!(p.changed_tiles(&before).is_empty());
    assert!(!p.same_as(&p.convert(Depth::Float)));
}

#[test]
fn remembered_bounds_follow_every_kind_of_write() {
    let mut p = Pixels::new(Depth::Eight);
    p.write_rect(IRect::new(10, 10, 4, 4), &vec![RED; 16]);
    assert_eq!(p.alpha_bounds(), IRect::new(10, 10, 4, 4));
    // A clone remembers it too, then diverges when written.
    let mut q = p.clone();
    assert_eq!(q.alpha_bounds(), IRect::new(10, 10, 4, 4));
    q.write_rect(IRect::new(300, 5, 2, 2), &[RED; 4]);
    assert_eq!(q.alpha_bounds(), IRect::new(10, 5, 292, 9));
    assert_eq!(p.alpha_bounds(), IRect::new(10, 10, 4, 4));
    q.write_rect(IRect::new(300, 5, 2, 2), &[[0.0; 4]; 4]);
    assert_eq!(q.alpha_bounds(), IRect::new(10, 10, 4, 4));
}
