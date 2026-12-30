//! Resolution, EXIF and XMP in PNG chunks.

use super::Found;
use super::crc::crc32;

const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const XMP_KEYWORD: &[u8] = b"XML:com.adobe.xmp";
/// Signature plus the whole 25-byte IHDR chunk.
const AFTER_HEADER: usize = 8 + 25;

/// The chunks as (type, data), stopping at the first image data chunk.
fn chunks(bytes: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut out = Vec::new();
    let mut at = 8;
    while let Some(head) = bytes.get(at..at + 8) {
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let kind = [head[4], head[5], head[6], head[7]];
        let Some(data) = bytes.get(at + 8..at + 8 + len) else {
            break;
        };
        if &kind == b"IDAT" {
            break;
        }
        out.push((kind, data));
        at += 12 + len;
    }
    out
}

pub fn read(bytes: &[u8]) -> Found {
    let mut found = Found::default();
    if !bytes.starts_with(SIGNATURE) {
        return found;
    }
    for (kind, data) in chunks(bytes) {
        match &kind {
            b"pHYs" if data.len() == 9 && data[8] == 1 => {
                let per_metre = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                if per_metre > 0 {
                    found.dpi = Some(super::snap_dpi(per_metre as f32 * 0.0254));
                }
            }
            b"eXIf" => found.meta.exif = data.to_vec(),
            b"iTXt" => {
                if let Some(xmp) = xmp_text(data) {
                    found.meta.xmp = xmp.to_vec();
                } else if data.starts_with(XMP_KEYWORD) {
                    found
                        .notes
                        .push("Compressed XMP in this PNG was not read.".into());
                }
            }
            _ => {}
        }
    }
    found
}

/// The text of an uncompressed XMP iTXt chunk.
fn xmp_text(data: &[u8]) -> Option<&[u8]> {
    let rest = data.strip_prefix(XMP_KEYWORD)?.strip_prefix(&[0])?;
    let (flag, rest) = rest.split_first()?;
    let (_method, rest) = rest.split_first()?;
    if *flag != 0 {
        return None;
    }
    // Language tag and translated keyword, each ended by a zero.
    let mut parts = rest.splitn(3, |b| *b == 0);
    parts.next()?;
    parts.next()?;
    parts.next()
}

fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 12);
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&[kind, data]).to_be_bytes());
    out
}

/// Adds the resolution (and XMP, when given) right after the header chunk.
pub fn inject(mut png: Vec<u8>, dpi: f32, xmp: &[u8]) -> Vec<u8> {
    if png.len() < AFTER_HEADER || !png.starts_with(SIGNATURE) {
        return png;
    }
    let per_metre = (f64::from(dpi) / 0.0254).round() as u32;
    let mut phys = [0u8; 9];
    phys[..4].copy_from_slice(&per_metre.to_be_bytes());
    phys[4..8].copy_from_slice(&per_metre.to_be_bytes());
    phys[8] = 1;
    let mut extra = chunk(b"pHYs", &phys);
    if !xmp.is_empty() {
        let mut text = XMP_KEYWORD.to_vec();
        text.extend_from_slice(&[0, 0, 0, 0, 0]);
        text.extend_from_slice(xmp);
        extra.extend(chunk(b"iTXt", &text));
    }
    png.splice(AFTER_HEADER..AFTER_HEADER, extra);
    png
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny() -> Vec<u8> {
        let mut png = SIGNATURE.to_vec();
        png.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0]));
        png.extend(chunk(b"IDAT", &[0]));
        png
    }

    #[test]
    fn resolution_and_xmp_survive() {
        let png = inject(tiny(), 300.0, b"<x:xmpmeta/>");
        let found = read(&png);
        assert!((found.dpi.unwrap_or(0.0) - 300.0).abs() < 0.01);
        assert_eq!(found.meta.xmp, b"<x:xmpmeta/>");
    }

    #[test]
    fn chunks_stay_well_formed() {
        let png = inject(tiny(), 72.0, b"");
        let kinds: Vec<_> = chunks(&png).iter().map(|(k, _)| *k).collect();
        assert_eq!(kinds, vec![*b"IHDR", *b"pHYs"]);
    }
}
