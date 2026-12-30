//! Resolution, XMP and IPTC in JPEG marker segments.

use super::Found;

const XMP_HEADER: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const PHOTOSHOP_HEADER: &[u8] = b"Photoshop 3.0\0";
const IPTC_RESOURCE: u16 = 0x0404;
/// The most one segment can carry after its two length bytes.
const MAX_SEGMENT: usize = 65_533;

/// Marker segments up to the image data, as (marker, payload).
fn segments(bytes: &[u8]) -> Vec<(u8, &[u8])> {
    let mut out = Vec::new();
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return out;
    }
    let mut at = 2;
    while let Some(head) = bytes.get(at..at + 4) {
        if head[0] != 0xFF || head[1] == 0xDA {
            break;
        }
        let len = usize::from(u16::from_be_bytes([head[2], head[3]]));
        let Some(payload) = bytes.get(at + 4..at + 2 + len) else {
            break;
        };
        out.push((head[1], payload));
        at += 2 + len;
    }
    out
}

pub fn read(bytes: &[u8]) -> Found {
    let mut found = Found::default();
    for (marker, data) in segments(bytes) {
        match marker {
            0xE0 if data.starts_with(b"JFIF\0") && data.len() >= 12 => {
                let x = f32::from(u16::from_be_bytes([data[8], data[9]]));
                found.dpi = match data[7] {
                    1 if x > 0.0 => Some(x),
                    2 if x > 0.0 => Some(super::snap_dpi(x * 2.54)),
                    _ => None,
                };
            }
            0xE1 if data.starts_with(b"Exif\0\0") => found.meta.exif = data[6..].to_vec(),
            0xE1 if data.starts_with(XMP_HEADER) => {
                found.meta.xmp = data[XMP_HEADER.len()..].to_vec()
            }
            0xED if data.starts_with(PHOTOSHOP_HEADER) => {
                let data = &data[PHOTOSHOP_HEADER.len()..];
                found.records.extend_from_slice(data);
                if let Some(iptc) = iptc_resource(data) {
                    found.meta.iptc = iptc.to_vec();
                }
            }
            _ => {}
        }
    }
    found
}

/// The IPTC record inside Photoshop image resources ("8BIM" blocks).
fn iptc_resource(mut data: &[u8]) -> Option<&[u8]> {
    while data.len() >= 12 && data.starts_with(b"8BIM") {
        let id = u16::from_be_bytes([data[4], data[5]]);
        // A Pascal string name, padded so its length field plus text is even.
        let name = usize::from(data[6]);
        let skip = 7 + name + (name + 1) % 2;
        let size_at = data.get(skip..skip + 4)?;
        let size = u32::from_be_bytes([size_at[0], size_at[1], size_at[2], size_at[3]]) as usize;
        let body = data.get(skip + 4..skip + 4 + size)?;
        if id == IPTC_RESOURCE {
            return Some(body);
        }
        data = data.get(skip + 4 + size + size % 2..)?;
    }
    None
}

fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, marker];
    out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// Adds XMP, IPTC and saved paths in segments after the leading JFIF segment. Blocks too big
/// for one segment are listed in the returned notes.
pub fn inject(mut jpeg: Vec<u8>, xmp: &[u8], iptc: &[u8], paths: &[u8]) -> (Vec<u8>, Vec<String>) {
    let mut notes = Vec::new();
    let mut extra = Vec::new();
    if !xmp.is_empty() {
        if XMP_HEADER.len() + xmp.len() <= MAX_SEGMENT {
            extra.extend(segment(0xE1, &[XMP_HEADER, xmp].concat()));
        } else {
            notes.push("The XMP data is too large for a JPEG and was not saved.".into());
        }
    }
    let mut records = Vec::new();
    if !iptc.is_empty() {
        let mut body = Vec::new();
        body.extend_from_slice(b"8BIM");
        body.extend_from_slice(&IPTC_RESOURCE.to_be_bytes());
        body.extend_from_slice(&[0, 0]);
        body.extend_from_slice(&(iptc.len() as u32).to_be_bytes());
        body.extend_from_slice(iptc);
        if iptc.len() % 2 == 1 {
            body.push(0);
        }
        records.push((body, "IPTC data is"));
    }
    if !paths.is_empty() {
        records.push((paths.to_vec(), "paths are"));
    }
    let mut body = PHOTOSHOP_HEADER.to_vec();
    for (record, what) in records {
        if body.len() + record.len() <= MAX_SEGMENT {
            body.extend(record);
        } else {
            notes.push(format!("The {what} too large for a JPEG and not saved."));
        }
    }
    if body.len() > PHOTOSHOP_HEADER.len() {
        extra.extend(segment(0xED, &body));
    }
    let first = segments(&jpeg).first().map_or(2, |(_, p)| 4 + p.len());
    let at = if jpeg.get(2..4) == Some(&[0xFF, 0xE0]) {
        2 + first
    } else {
        2
    };
    if jpeg.len() >= at {
        jpeg.splice(at..at, extra);
    }
    (jpeg, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny() -> Vec<u8> {
        let mut jpeg = vec![0xFF, 0xD8];
        jpeg.extend(segment(0xE0, b"JFIF\0\x01\x01\x01\x01\x2C\x01\x2C\0\0"));
        jpeg.extend([0xFF, 0xDA, 0, 2]);
        jpeg
    }

    #[test]
    fn xmp_iptc_and_density_are_read_back() {
        let (jpeg, notes) = inject(tiny(), b"<xmp/>", b"\x1c\x02\x05\x00\x03abc", b"");
        assert!(notes.is_empty());
        let found = read(&jpeg);
        assert!((found.dpi.unwrap_or(0.0) - 300.0).abs() < 0.01);
        assert_eq!(found.meta.xmp, b"<xmp/>");
        assert_eq!(found.meta.iptc, b"\x1c\x02\x05\x00\x03abc");
    }

    #[test]
    fn oversized_xmp_is_reported() {
        let (_, notes) = inject(tiny(), &vec![b'x'; 70_000], b"", b"");
        assert_eq!(notes.len(), 1);
    }
}
