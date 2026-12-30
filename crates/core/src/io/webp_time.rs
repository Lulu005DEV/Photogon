//! Sets how long the last frame of an animated WebP stays.
//!
//! The encoder in use works out the last frame's time itself (it guesses from
//! the frame before) and cannot be told. The time is a 24-bit number inside
//! the frame's `ANMF` chunk, so it can be written in place without moving
//! anything else in the file.

/// Writes `delay_ms` into the last frame. Leaves the bytes alone when they are
/// not an animated WebP, or the number does not fit in 24 bits.
pub fn set_last_frame(webp: &mut [u8], delay_ms: u32) -> bool {
    if webp.len() < 12 || &webp[..4] != b"RIFF" || &webp[8..12] != b"WEBP" || delay_ms >= 1 << 24 {
        return false;
    }
    let mut at = 12;
    let mut last = None;
    while at + 8 <= webp.len() {
        let size = u32::from_le_bytes([webp[at + 4], webp[at + 5], webp[at + 6], webp[at + 7]]);
        let start = at + 8;
        // The frame header is 16 bytes: x, y, width, height, time, flags.
        if &webp[at..at + 4] == b"ANMF" && size >= 16 && start + 16 <= webp.len() {
            last = Some(start + 12);
        }
        let Some(next) = start.checked_add(size as usize + (size as usize & 1)) else {
            break;
        };
        at = next;
    }
    let Some(time) = last else {
        return false;
    };
    webp[time..time + 3].copy_from_slice(&delay_ms.to_le_bytes()[..3]);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A RIFF file with two frames of 100 and 150 ms, and an odd-sized chunk.
    fn file() -> Vec<u8> {
        let mut body = b"WEBP".to_vec();
        body.extend(b"VP8X");
        body.extend(10u32.to_le_bytes());
        body.extend([0u8; 10]);
        for time in [100u32, 150] {
            body.extend(b"ANMF");
            body.extend(17u32.to_le_bytes());
            body.extend([0u8; 12]);
            body.extend(&time.to_le_bytes()[..3]);
            body.push(0);
            body.push(7); // odd size: one byte of padding follows
            body.push(0);
        }
        let mut out = b"RIFF".to_vec();
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
        out
    }

    fn times(webp: &[u8]) -> Vec<u32> {
        let mut at = 12;
        let mut found = Vec::new();
        while at + 8 <= webp.len() {
            let size = u32::from_le_bytes([webp[at + 4], webp[at + 5], webp[at + 6], webp[at + 7]])
                as usize;
            if &webp[at..at + 4] == b"ANMF" {
                let t = at + 8 + 12;
                found.push(u32::from_le_bytes([webp[t], webp[t + 1], webp[t + 2], 0]));
            }
            at += 8 + size + (size & 1);
        }
        found
    }

    #[test]
    fn only_the_last_frame_changes() {
        let mut bytes = file();
        assert_eq!(times(&bytes), [100, 150]);
        assert!(set_last_frame(&mut bytes, 300));
        assert_eq!(times(&bytes), [100, 300]);
    }

    #[test]
    fn other_files_are_left_alone() {
        let mut png = b"\x89PNG\r\n\x1a\n and more bytes".to_vec();
        let before = png.clone();
        assert!(!set_last_frame(&mut png, 100));
        assert_eq!(png, before);
        let mut bytes = file();
        assert!(!set_last_frame(&mut bytes, 1 << 24));
        assert_eq!(times(&bytes), [100, 150]);
        assert!(!set_last_frame(&mut [], 5));
    }
}
