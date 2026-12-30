//! Outlines as a PSD keeps them, in vector masks, shapes and saved paths:
//! records of 26 bytes, with places as fractions of the canvas.

use super::out::Out;
use crate::doc::{Anchor, CombineOp, PenPath, Point, SubPath};
use crate::geom::IRect;

/// Kinds of record. Open lines have the ones three further on.
const LENGTH: u16 = 0;
const SMOOTH: u16 = 1;
const CORNER: u16 = 2;
const OPEN: u16 = 3;
const RULE: u16 = 6;
const START: u16 = 8;

const RECORD: usize = 26;

/// Which parts of an outline are inside it where it crosses itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inside {
    /// Overlaps are holes.
    EvenOdd,
    /// Only parts that run the other way cut holes.
    Winding,
}

fn spot(out: &mut Out, p: Point, size: IRect) {
    let part = |v: f32, long: i32| {
        let v = f64::from(v) / f64::from(long.max(1));
        // Eight bits before the point, of which one is the sign.
        (v.clamp(-127.0, 127.0) * f64::from(1 << 24)).round() as i32
    };
    out.i32(part(p[1], size.h));
    out.i32(part(p[0], size.w));
}

fn straight(a: &Anchor) -> bool {
    a.before == a.point && a.after == a.point
}

/// Whether the two handles lie on one line, so that one moves the other.
fn linked(a: &Anchor) -> bool {
    let d = |p: Point| (p[0] - a.point[0], p[1] - a.point[1]);
    let (b, f) = (d(a.before), d(a.after));
    let cross = b.0 * f.1 - b.1 * f.0;
    let long = (b.0.hypot(b.1) * f.0.hypot(f.1)).max(1e-6);
    !straight(a) && (cross / long).abs() < 0.01 && b.0 * f.0 + b.1 * f.1 < 0.0
}

fn subpath(out: &mut Out, sub: &SubPath, first: bool, inside: Inside, size: IRect) {
    let open = if sub.closed { 0 } else { OPEN };
    out.u16(LENGTH + open);
    out.u16(sub.anchors.len() as u16);
    out.i16(match sub.op {
        // A part with no operation belongs to the one before it.
        None if !first => -1,
        None | Some(CombineOp::Add) => 1,
        Some(CombineOp::Subtract) => 2,
        Some(CombineOp::Intersect) => 3,
        Some(CombineOp::Exclude) => 0,
    });
    out.u16(match inside {
        Inside::EvenOdd => 1,
        Inside::Winding => 2,
    });
    out.zeros(RECORD - 8);
    for a in &sub.anchors {
        out.u16(if linked(a) { SMOOTH } else { CORNER } + open);
        [a.before, a.point, a.after]
            .into_iter()
            .for_each(|p| spot(out, p, size));
    }
}

/// The records of a path. `whole` starts with everything inside.
pub fn records(out: &mut Out, path: &PenPath, size: IRect, inside: Inside, whole: bool) {
    out.u16(RULE);
    out.zeros(RECORD - 2);
    out.u16(START);
    out.u16(u16::from(whole));
    out.zeros(RECORD - 4);
    let parts = path.subpaths.iter().filter(|s| s.anchors.len() > 1);
    for (i, sub) in parts.enumerate() {
        subpath(out, sub, i == 0, inside, size);
    }
}

/// The block of a vector mask or a shape's outline.
pub fn mask(path: &PenPath, size: IRect, inside: Inside, whole: bool, off: bool) -> Vec<u8> {
    let mut out = Out::default();
    out.u32(3);
    out.u32(if off { 4 } else { 0 });
    records(&mut out, path, size, inside, whole);
    out.pad(0, 4);
    out.bytes
}

#[cfg(test)]
mod tests {
    use super::super::super::path_in;
    use super::*;

    #[test]
    fn a_path_comes_back() {
        let size = IRect::new(0, 0, 200, 100);
        let mut curve = Anchor::corner([50.0, 20.0]);
        curve.pull([60.0, 25.0]);
        let sub = |anchors, closed, op| SubPath {
            anchors,
            closed,
            op,
        };
        let square = [[10.0, 10.0], [90.0, 10.0], [90.0, 90.0], [10.0, 90.0]];
        let path = PenPath {
            name: "Way".into(),
            subpaths: vec![
                sub(square.map(Anchor::corner).to_vec(), true, None),
                sub(
                    vec![
                        curve,
                        Anchor::corner([120.0, 80.0]),
                        Anchor::corner([30.0, 70.0]),
                    ],
                    true,
                    Some(CombineOp::Subtract),
                ),
            ],
            ..PenPath::default()
        };
        let mut out = Out::default();
        records(&mut out, &path, size, Inside::EvenOdd, false);
        assert_eq!(out.bytes.len(), RECORD * (2 + 5 + 4));
        let read = path_in::saved("Way", &out.bytes, (200.0, 100.0), false).unwrap();
        assert_eq!(read, path);
    }
}
