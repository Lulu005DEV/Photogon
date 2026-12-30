//! One channel on its own in a block of its own: the mask of smart filters.

use super::channel::Rows;
use super::picture::{area, gray, sane};
use super::{Cursor, Raw};
use crate::tile::Plane;

/// A sheet on its own that hides nothing outside its rectangle.
pub fn read(raw: &Raw, rect: [i32; 4], packing: u16, data: &[u8]) -> Option<Plane<u8>> {
    let rect = area(rect);
    if rect.is_empty() || !sane(rect, raw.bits, data.len()) {
        return None;
    }
    let mut plane = Plane::new(255);
    let (w, h) = (rect.w as usize, rect.h as usize);
    let long = long_lengths(data, h);
    let mut rows = Rows::of(Cursor::new(data), packing, raw.bits, w, h, long);
    gray(&mut rows, rect, &mut plane);
    Some(plane)
}

/// Whether the lengths of packed rows take four bytes each. Photoshop writes
/// such a sheet that way in every file, as if it were a PSB; Photogon up to
/// 0.3.5 wrote two.
fn long_lengths(data: &[u8], rows: usize) -> bool {
    let Some(table) = data.get(..rows * 4) else {
        return false;
    };
    let each = table.as_chunks::<4>().0;
    let packed: u64 = each.iter().map(|&b| u64::from(u32::from_be_bytes(b))).sum();
    packed + table.len() as u64 == data.len() as u64
}

#[cfg(test)]
mod tests {
    use super::long_lengths;

    #[test]
    fn four_byte_lengths_are_told_from_two_byte_ones() {
        // Two rows of a run of one value each.
        let long = [0, 0, 0, 2, 0, 0, 0, 2, 0x81, 255, 0x81, 0];
        assert!(long_lengths(&long, 2));
        let short = [0, 2, 0, 2, 0x81, 255, 0x81, 0];
        assert!(!long_lengths(&short, 2));
        assert!(!long_lengths(&short[..5], 2));
    }
}
