//! Reading the bytes of a Photoshop brush file: big-endian numbers and the
//! run-length coding of tip pictures.

/// A cursor over the file that never panics: reads past the end are errors.
pub struct Reader<'a> {
    bytes: &'a [u8],
    pub pos: usize,
}

pub type Fail = &'static str;

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    pub fn at_end(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    pub fn left(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    /// Goes on to a multiple of `to` bytes.
    pub fn align(&mut self, to: usize) {
        self.pos = self.pos.next_multiple_of(to).min(self.bytes.len());
    }

    /// Text led by a one-byte length.
    pub fn pascal(&mut self) -> Result<String, Fail> {
        let count = usize::from(self.u8()?);
        Ok(String::from_utf8_lossy(self.take(count)?).into_owned())
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8], Fail> {
        let end = self.pos.checked_add(n).ok_or("the file is damaged")?;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or("the file ends too soon")?;
        self.pos = end;
        Ok(slice)
    }

    pub fn skip(&mut self, n: usize) -> Result<(), Fail> {
        self.take(n).map(|_| ())
    }

    pub fn u8(&mut self) -> Result<u8, Fail> {
        Ok(self.take(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16, Fail> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn u32(&mut self) -> Result<u32, Fail> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn i32(&mut self) -> Result<i32, Fail> {
        Ok(self.u32()? as i32)
    }

    /// A length and then that many UTF-16 characters (the name of a brush).
    pub fn name(&mut self) -> Result<String, Fail> {
        let count = self.u32()? as usize;
        if count > 4096 {
            return Err("a brush name is too long");
        }
        let units: Vec<u16> = (0..count).map(|_| self.u16()).collect::<Result<_, _>>()?;
        let text = String::from_utf16_lossy(&units);
        Ok(text.trim_end_matches('\0').trim().to_owned())
    }
}

/// Unpacks `height` rows of `row_len` bytes coded with PackBits, each row
/// preceded (in a table at the start) by its coded length.
pub fn unpack_rows(r: &mut Reader, height: usize, row_len: usize) -> Result<Vec<u8>, Fail> {
    let lengths: Vec<usize> = (0..height)
        .map(|_| r.u16().map(usize::from))
        .collect::<Result<_, _>>()?;
    let mut out = Vec::with_capacity(height * row_len);
    for coded in lengths {
        let row = r.take(coded)?;
        let start = out.len();
        let mut i = 0;
        while i < row.len() && out.len() - start < row_len {
            let n = row[i] as i8;
            i += 1;
            if n >= 0 {
                let count = n as usize + 1;
                let chunk = row.get(i..i + count).ok_or("a tip picture is damaged")?;
                out.extend_from_slice(chunk);
                i += count;
            } else if n != -128 {
                let value = *row.get(i).ok_or("a tip picture is damaged")?;
                i += 1;
                out.extend(std::iter::repeat_n(value, (1 - i16::from(n)) as usize));
            }
        }
        // A row that came out short or long is padded or cut to fit.
        out.resize(start + row_len, 0);
    }
    Ok(out)
}
