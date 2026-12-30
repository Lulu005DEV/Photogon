//! The image resource blocks of a PSD, read straight from the file because
//! `ag-psd` does not expose all of them.

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    let field = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes(field.try_into().ok()?) as usize)
}

/// The image resource blocks as (id, data), stopping at a malformed one.
pub fn blocks(bytes: &[u8]) -> impl Iterator<Item = (u16, &[u8])> {
    named(bytes).map(|(id, _, data)| (id, data))
}

/// The same with each block's name, which only paths have.
pub fn named(bytes: &[u8]) -> impl Iterator<Item = (u16, String, &[u8])> {
    // A 26-byte header, the colour mode section, then the resources.
    let section = u32_at(bytes, 26)
        .and_then(|colour| 30_usize.checked_add(colour))
        .and_then(|start| {
            let length = u32_at(bytes, start)?;
            bytes.get(start.checked_add(4)?..)?.get(..length)
        });
    listed(section.unwrap_or(&[]))
}

/// Blocks that follow each other without anything round them, as a JPEG or
/// TIFF has them.
pub fn listed(mut rest: &[u8]) -> impl Iterator<Item = (u16, String, &[u8])> {
    std::iter::from_fn(move || {
        let (signature, after) = rest.split_at_checked(4)?;
        if !matches!(signature, b"8BIM" | b"MeSa" | b"AgHg" | b"PHUT" | b"DCSR") {
            return None;
        }
        let id = u16::from_be_bytes(after.get(..2)?.try_into().ok()?);
        // The Pascal-style name and the data are padded to even lengths.
        let letters = usize::from(*after.get(2)?);
        let name = String::from_utf8_lossy(after.get(3..3 + letters)?).into_owned();
        let at = 2 + ((letters + 2) & !1);
        let size = u32_at(after, at)?;
        let data = after.get(at + 4..)?.get(..size)?;
        rest = after.get(at + 4 + size + (size & 1)..).unwrap_or(&[]);
        Some((id, name, data))
    })
}

#[cfg(test)]
mod tests {
    use super::{blocks, named};

    fn file(blocks: &[(u16, &str, &[u8])]) -> Vec<u8> {
        let mut section = Vec::new();
        for (id, name, data) in blocks {
            section.extend_from_slice(b"8BIM");
            section.extend_from_slice(&id.to_be_bytes());
            section.push(name.len() as u8);
            section.extend_from_slice(name.as_bytes());
            if name.len() % 2 == 0 {
                section.push(0);
            }
            section.extend_from_slice(&(data.len() as u32).to_be_bytes());
            section.extend_from_slice(data);
            section.resize(section.len() + (data.len() & 1), 0);
        }
        let mut out = vec![0; 30];
        out.extend_from_slice(&(section.len() as u32).to_be_bytes());
        out.extend(section);
        out
    }

    #[test]
    fn blocks_come_with_their_names() {
        let bytes = file(&[
            (1039, "", b"icc"),
            (2000, "Path 1", b"ab"),
            (1058, "x", b""),
        ]);
        let all: Vec<_> = named(&bytes).collect();
        assert_eq!(all[0], (1039, String::new(), &b"icc"[..]));
        assert_eq!(all[1], (2000, "Path 1".into(), &b"ab"[..]));
        assert_eq!((all.len(), all[2].1.as_str()), (3, "x"));
    }

    #[test]
    fn damaged_files_are_quiet() {
        assert_eq!(blocks(b"8BPS").count(), 0);
        assert_eq!(blocks(&[0xff; 64]).count(), 0);
    }
}
