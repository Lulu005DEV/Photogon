//! Samples of an image made ready for a PDF.

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use crate::io::IoError;

pub(super) fn deflate(bytes: &[u8]) -> Result<Vec<u8>, IoError> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::new(6));
    encoder.write_all(bytes)?;
    Ok(encoder.finish()?)
}

/// Each row is stored as its difference from the row above, which Flate
/// squeezes much better (PDF's PNG "Up" predictor, tag byte 2 on every row).
pub(super) fn up_rows(samples: &[u8], row_bytes: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() + samples.len() / row_bytes.max(1));
    for (n, row) in samples.chunks_exact(row_bytes).enumerate() {
        out.push(2);
        if n == 0 {
            out.extend_from_slice(row);
        } else {
            let above = &samples[(n - 1) * row_bytes..n * row_bytes];
            out.extend(row.iter().zip(above).map(|(a, b)| a.wrapping_sub(*b)));
        }
    }
    out
}

/// Gives empty pixels the colour of a neighbour in their row. Viewers smooth
/// a picture and its transparency separately, so the colour hidden under
/// empty pixels (black, when flattened) would otherwise show as a dark rim.
pub(super) fn bleed(samples: &mut [u8], alpha: &[u8], width: usize, each: usize) {
    for (row, a) in samples
        .chunks_exact_mut(width * each)
        .zip(alpha.chunks_exact(width))
    {
        let mut last = a.iter().position(|&v| v != 0);
        let Some(first) = last else { continue };
        for x in 0..first {
            row.copy_within(first * each..first * each + each, x * each);
        }
        for (x, &alpha_here) in a.iter().enumerate().skip(first) {
            if alpha_here == 0 {
                if let Some(from) = last {
                    row.copy_within(from * each..from * each + each, x * each);
                }
            } else {
                last = Some(x);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_pixels_take_a_neighbours_colour() {
        // One row: empty, red, empty, empty, blue, empty.
        let mut rgb = vec![0, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0];
        let alpha = [0, 255, 0, 0, 255, 0];
        bleed(&mut rgb, &alpha, 6, 3);
        let px: Vec<&[u8]> = rgb.chunks(3).collect();
        assert_eq!(px[0], [255, 0, 0], "the leading one looks ahead");
        assert_eq!(px[2], [255, 0, 0]);
        assert_eq!(px[3], [255, 0, 0]);
        assert_eq!(px[4], [0, 0, 255], "solid pixels are untouched");
        assert_eq!(px[5], [0, 0, 255]);
    }

    #[test]
    fn rows_are_stored_as_differences_from_the_row_above() {
        let out = up_rows(&[10, 20, 11, 22], 2);
        assert_eq!(out, vec![2, 10, 20, 2, 1, 2]);
    }
}
