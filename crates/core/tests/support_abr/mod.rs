//! Builds small Photoshop brush files by hand for the import tests.

pub fn u16b(v: u16) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

pub fn u32b(v: u32) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

/// A sampled tip's bounds, depth, compression flag and picture.
pub fn picture(w: i32, h: i32, depth: u16, packed: bool, rows: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for v in [0, 0, h, w] {
        out.extend(v.to_be_bytes());
    }
    out.extend(u16b(depth));
    out.push(u8::from(packed));
    if packed {
        let coded: Vec<Vec<u8>> = rows.iter().map(|r| pack(r)).collect();
        for c in &coded {
            out.extend(u16b(c.len() as u16));
        }
        coded.iter().for_each(|c| out.extend(c));
    } else {
        rows.iter().for_each(|r| out.extend(r));
    }
    out
}

/// PackBits with only literal runs and one repeat run, enough to exercise both.
pub fn pack(row: &[u8]) -> Vec<u8> {
    if row.len() > 2 && row.iter().all(|&b| b == row[0]) {
        return vec![(1 - row.len() as i16) as i8 as u8, row[0]];
    }
    let mut out = vec![(row.len() - 1) as u8];
    out.extend(row);
    out
}

/// One brush entry of a version 1 or 2 file.
pub fn old_entry(version: u16, kind: u16, name: &str, pic: &[u8]) -> Vec<u8> {
    let mut body = vec![0u8; 6];
    if version == 2 {
        let units: Vec<u16> = name.encode_utf16().collect();
        body.extend(u32b(units.len() as u32 + 1));
        units.iter().for_each(|u| body.extend(u16b(*u)));
        body.extend(u16b(0));
    }
    body.extend([0u8; 9]);
    if kind == 1 {
        // A computed brush is nothing but its numbers.
        body.clear();
    }
    body.extend(pic);
    let mut out = u16b(kind);
    out.extend(u32b(body.len() as u32));
    out.extend(body);
    out
}

pub fn old_file(version: u16, entries: &[Vec<u8>]) -> Vec<u8> {
    let mut out = u16b(version);
    out.extend(u16b(entries.len() as u16));
    entries.iter().for_each(|e| out.extend(e));
    out
}

/// A version 6 file with the given sampled records and an optional `desc`.
pub fn new_file(sub: u16, pics: &[Vec<u8>], presets: bool) -> Vec<u8> {
    let mut samp = Vec::new();
    for pic in pics {
        // The name the file has for it, then bytes no one knows.
        let mut rec = vec![36u8];
        rec.extend(format!("{:036}", samp.len()).bytes());
        rec.extend(vec![0u8; if sub == 1 { 10 } else { 264 }]);
        rec.extend(pic);
        let size = rec.len();
        samp.extend(u32b(size as u32));
        samp.extend(rec);
        samp.resize(samp.len().div_ceil(4) * 4, 0);
    }
    let mut out = u16b(6);
    out.extend(u16b(sub));
    out.extend(b"8BIMsamp");
    out.extend(u32b(samp.len() as u32));
    out.extend(samp);
    if presets {
        out.extend(b"8BIMdesc");
        out.extend(u32b(4));
        out.extend([0u8; 4]);
    }
    out
}
