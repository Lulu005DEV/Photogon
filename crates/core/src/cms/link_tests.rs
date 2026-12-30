#![allow(clippy::unwrap_used)]

use super::*;

/// A link with one table in it.
fn profile(table: &[u8]) -> Vec<u8> {
    let mut out = vec![0; 128];
    out[12..24].copy_from_slice(b"linkRGB RGB ");
    out.extend(1u32.to_be_bytes());
    out.extend(b"A2B0");
    out.extend(144u32.to_be_bytes());
    out.extend((table.len() as u32).to_be_bytes());
    out.extend(table);
    out
}

/// Two points a side, red and blue changed over, with 16 bits.
fn swapped() -> Vec<u8> {
    let points = (0..8).flat_map(|i| [i & 1, (i >> 1) & 1, i >> 2]);
    points
        .flat_map(|v| (v as u16 * 65_535).to_be_bytes())
        .collect()
}

#[test]
fn the_newer_kind_is_read_in_its_order() {
    // Curves that do nothing at 32, the grid at 68, and squares before it.
    let mut t = b"mAB \0\0\0\0\x03\x03\0\0".to_vec();
    for at in [32u32, 0, 0, 68, 136] {
        t.extend(at.to_be_bytes());
    }
    for _ in 0..3 {
        t.extend(b"curv\0\0\0\0\0\0\0\0");
    }
    t.extend([2, 2, 2]);
    t.extend([0; 13]);
    t.extend([2, 0, 0, 0]);
    t.extend(swapped());
    for _ in 0..3 {
        t.extend(b"curv\0\0\0\0\0\0\0\x01\x02\0\0\0");
    }
    let link = Link::parse(&profile(&t)).unwrap();
    let c = link.color([0.5, 1.0, 0.0]);
    let want = [0.0, 1.0, 0.25];
    assert!((0..3).all(|k| (c[k] - want[k]).abs() < 1e-3), "{c:?}");
}

#[test]
fn the_older_kind_is_read_too() {
    let mut t = b"mft2\0\0\0\0\x03\x03\x02\0".to_vec();
    t.extend([0; 36]);
    t.extend([0, 2, 0, 2]);
    let line = [[0u8, 0], [255, 255]].concat();
    t.extend(line.repeat(3));
    t.extend(swapped());
    t.extend(line.repeat(3));
    let link = Link::parse(&profile(&t)).unwrap();
    let c = link.color([0.2, 0.4, 0.8]);
    assert!((c[0] - 0.8).abs() + (c[1] - 0.4).abs() + (c[2] - 0.2).abs() < 1e-3);
}

#[test]
fn what_is_cut_short_is_refused() {
    let whole = profile(&b"mAB \0\0\0\0\x03\x03\0\0".repeat(3));
    for long in 0..whole.len() {
        assert!(Link::parse(&whole[..long]).is_none());
    }
    assert!(Link::parse(b"").is_none());
}
