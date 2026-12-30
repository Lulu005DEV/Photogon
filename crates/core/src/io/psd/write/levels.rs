//! The Levels block. The library writes all its channels in one row, but after
//! the 29 that the first version of the block had room for, a mark and a count
//! have to come before the rest.

/// Bytes of a channel.
const CHANNEL: usize = 10;
/// The version, and the channels that came first.
const FIRST: usize = 2 + 29 * CHANNEL;
/// All that Photoshop writes.
const ALL: u16 = 62;

/// The block as Photoshop has it, from the one without the mark.
pub fn marked(data: &[u8]) -> Vec<u8> {
    let Some((first, rest)) = data.split_at_checked(FIRST) else {
        return data.to_vec();
    };
    let mut out = first.to_vec();
    out.extend_from_slice(b"Lvls");
    out.extend_from_slice(&3u16.to_be_bytes());
    out.extend_from_slice(&ALL.to_be_bytes());
    let more = usize::from(ALL) * CHANNEL + 2 - FIRST;
    out.extend(rest.iter().take(more));
    // Filled up to four bytes.
    out.resize(out.len().next_multiple_of(4), 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_stands_after_twenty_nine_channels() {
        let data: Vec<u8> = (0..632).map(|i| (i % 251) as u8).collect();
        let out = marked(&data);
        assert_eq!(out.len(), 632);
        assert_eq!(out[..292], data[..292]);
        assert_eq!(out[292..300], *b"Lvls\x00\x03\x00\x3e");
        assert_eq!(out[300..630], data[292..622]);
        assert_eq!(out[630..], [0, 0]);
    }
}
