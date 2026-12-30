//! Bytes on their way into a PSD: big-endian numbers, text, and sections that
//! are led by their length.

#[derive(Default)]
pub struct Out {
    pub bytes: Vec<u8>,
}

impl Out {
    pub fn u8(&mut self, v: u8) {
        self.bytes.push(v);
    }

    pub fn u16(&mut self, v: u16) {
        self.bytes.extend(v.to_be_bytes());
    }

    pub fn i16(&mut self, v: i16) {
        self.bytes.extend(v.to_be_bytes());
    }

    pub fn u32(&mut self, v: u32) {
        self.bytes.extend(v.to_be_bytes());
    }

    pub fn i32(&mut self, v: i32) {
        self.bytes.extend(v.to_be_bytes());
    }

    pub fn f64(&mut self, v: f64) {
        self.bytes.extend(v.to_be_bytes());
    }

    pub fn put(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    /// A length: four bytes, or eight in the wide layout of a PSB.
    pub fn length(&mut self, v: usize, wide: bool) {
        if wide {
            self.bytes.extend((v as u64).to_be_bytes());
        } else {
            self.u32(v as u32);
        }
    }

    pub fn zeros(&mut self, count: usize) {
        self.bytes.resize(self.bytes.len() + count, 0);
    }

    /// Zeros up to a multiple of `to`, counted from `from`.
    pub fn pad(&mut self, from: usize, to: usize) {
        let over = (self.bytes.len() - from) % to;
        if over > 0 {
            self.zeros(to - over);
        }
    }

    /// Text led by its length in 16-bit units, with a closing zero.
    pub fn unicode(&mut self, text: &str) {
        let units: Vec<u16> = text.encode_utf16().collect();
        self.u32(units.len() as u32 + 1);
        units.iter().for_each(|u| self.u16(*u));
        self.u16(0);
    }

    /// The same without the zero, which some places count and others do not.
    pub fn unicode_bare(&mut self, text: &str) {
        let units: Vec<u16> = text.encode_utf16().collect();
        self.u32(units.len() as u32);
        units.iter().for_each(|u| self.u16(*u));
    }

    /// Text led by a one-byte length; the whole is padded to `pad` bytes.
    pub fn pascal(&mut self, text: &str, pad: usize) {
        let from = self.bytes.len();
        let plain = text
            .chars()
            .map(|c| if c.is_ascii() { c as u8 } else { b'?' });
        let letters: Vec<u8> = plain.take(255).collect();
        self.u8(letters.len() as u8);
        self.put(&letters);
        self.pad(from, pad);
    }

    /// What `write` puts, led by its length. The length counts the padding.
    pub fn section(&mut self, wide: bool, pad: usize, write: impl FnOnce(&mut Self)) {
        let at = self.bytes.len();
        self.length(0, wide);
        let from = self.bytes.len();
        write(self);
        self.pad(from, pad);
        let long = self.bytes.len() - from;
        let bytes = (long as u64).to_be_bytes();
        let bytes = if wide { &bytes[..] } else { &bytes[4..] };
        self.bytes[at..at + bytes.len()].copy_from_slice(bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::Out;

    #[test]
    fn sections_know_their_length_with_padding() {
        let mut out = Out::default();
        out.section(false, 4, |o| o.put(b"abcde"));
        assert_eq!(out.bytes, b"\0\0\0\x08abcde\0\0\0");
        let mut out = Out::default();
        out.section(true, 1, |o| o.u8(7));
        assert_eq!(out.bytes, [0, 0, 0, 0, 0, 0, 0, 1, 7]);
    }

    #[test]
    fn text_is_led_by_its_length() {
        let mut out = Out::default();
        out.pascal("ab", 4);
        out.unicode("é");
        assert_eq!(out.bytes, b"\x02ab\0\0\0\0\x02\0\xe9\0\0");
    }
}
