//! Reads big-endian numbers and strings off a slice, never past its end.

#[derive(Clone, Copy)]
pub struct Cursor<'a> {
    rest: &'a [u8],
}

macro_rules! number {
    ($name:ident, $kind:ty) => {
        pub fn $name(&mut self) -> Option<$kind> {
            let (head, rest) = self.rest.split_first_chunk()?;
            self.rest = rest;
            Some(<$kind>::from_be_bytes(*head))
        }
    };
}

impl<'a> Cursor<'a> {
    pub fn new(rest: &'a [u8]) -> Self {
        Self { rest }
    }

    number!(u8, u8);
    number!(u16, u16);
    number!(i16, i16);
    number!(u32, u32);
    number!(i32, i32);
    number!(u64, u64);
    number!(f64, f64);

    pub fn left(&self) -> usize {
        self.rest.len()
    }

    pub fn rest(&self) -> &'a [u8] {
        self.rest
    }

    pub fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.rest.split_at_checked(count)?;
        self.rest = rest;
        Some(head)
    }

    pub fn skip(&mut self, count: usize) -> Option<()> {
        self.take(count).map(|_| ())
    }

    pub fn tag(&mut self) -> Option<[u8; 4]> {
        self.take(4)?.try_into().ok()
    }

    /// A length of four bytes, or of eight in the wide layout.
    pub fn length(&mut self, wide: bool) -> Option<usize> {
        if wide {
            self.u64().and_then(|v| usize::try_from(v).ok())
        } else {
            self.u32().map(|v| v as usize)
        }
    }

    /// A block led by its length.
    pub fn section(&mut self, wide: bool) -> Option<Cursor<'a>> {
        let length = self.length(wide)?;
        // Files cut short still give what they have.
        self.take(length.min(self.left())).map(Cursor::new)
    }

    /// Text led by its length in 16-bit units, without its closing zero.
    pub fn unicode(&mut self) -> Option<String> {
        let count = self.u32()? as usize;
        let bytes = self.take(count.checked_mul(2)?)?;
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]))
            .collect();
        let text = String::from_utf16_lossy(&units);
        Some(text.trim_end_matches('\0').to_owned())
    }

    /// Text led by a one-byte length; the whole is padded to `pad` bytes.
    pub fn pascal(&mut self, pad: usize) -> Option<String> {
        let count = usize::from(self.u8()?);
        let text = String::from_utf8_lossy(self.take(count)?).into_owned();
        let over = (count + 1) % pad.max(1);
        if over > 0 {
            self.skip((pad - over).min(self.left()))?;
        }
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::Cursor;

    #[test]
    fn reads_numbers_text_and_stops_at_the_end() {
        let data = [0, 1, 2, b'a', b'b', 0, 0, 0, 2, 0, b'h', 0, 0, 9];
        let mut c = Cursor::new(&data);
        assert_eq!(c.u16(), Some(1));
        assert_eq!(c.pascal(2).as_deref(), Some("ab"));
        assert_eq!(c.left(), 8, "padded to four bytes");
        let mut c = Cursor::new(&data[5..]);
        assert_eq!(c.unicode().as_deref(), Some("h"));
        assert_eq!((c.u32(), c.left()), (None, 1));
        assert_eq!(c.take(9), None);
    }
}
