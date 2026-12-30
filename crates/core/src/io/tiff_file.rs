//! Puts a TIFF file together with the largest byte first, which is how the
//! layers inside it are written too.

use tiff::encoder::compression::{CompressionAlgorithm, Deflate, DeflateLevel, Lzw};

use super::IoError;
use super::options::TiffPacking;

/// What a tag's values are.
#[derive(Clone, Copy)]
pub enum Kind {
    Byte = 1,
    Ascii = 2,
    Short = 3,
    Long = 4,
    Rational = 5,
    Undefined = 7,
}

impl Kind {
    fn size(self) -> usize {
        match self {
            Self::Byte | Self::Ascii | Self::Undefined => 1,
            Self::Short => 2,
            Self::Long => 4,
            Self::Rational => 8,
        }
    }
}

/// The picture part: rows of whole pixels, their numbers with the largest
/// byte first.
pub struct Picture<'a> {
    pub width: u32,
    pub height: u32,
    pub samples: u16,
    /// Bytes in one number.
    pub wide: usize,
    pub data: &'a [u8],
}

pub struct TiffFile {
    out: Vec<u8>,
    tags: Vec<(u16, Kind, Vec<u8>)>,
}

/// Bytes in one strip, before packing. Files are read a strip at a time.
const STRIP: usize = 1 << 18;

impl TiffFile {
    pub fn new() -> Self {
        // The place of the list of tags is filled in at the end.
        Self {
            out: b"MM\0*\0\0\0\0".to_vec(),
            tags: Vec::new(),
        }
    }

    pub fn tag(&mut self, id: u16, kind: Kind, bytes: Vec<u8>) {
        self.tags.push((id, kind, bytes));
    }

    pub fn shorts(&mut self, id: u16, values: &[u16]) {
        let bytes = values.iter().flat_map(|v| v.to_be_bytes()).collect();
        self.tag(id, Kind::Short, bytes);
    }

    pub fn longs(&mut self, id: u16, values: &[u32]) {
        let bytes = values.iter().flat_map(|v| v.to_be_bytes()).collect();
        self.tag(id, Kind::Long, bytes);
    }

    /// Writes the pixels and the tags that describe them.
    pub fn picture(&mut self, p: &Picture, packing: TiffPacking) -> Result<(), IoError> {
        let row = p.width as usize * usize::from(p.samples) * p.wide;
        let rows = (STRIP / row.max(1)).max(1);
        let (mut places, mut lengths) = (Vec::new(), Vec::new());
        for strip in p.data.chunks(row * rows) {
            let from = self.out.len();
            match packing {
                TiffPacking::None => self.out.extend_from_slice(strip),
                TiffPacking::Lzw => drop(Lzw.write_to(&mut self.out, strip)?),
                TiffPacking::Zip => {
                    Deflate::with_level(DeflateLevel::Balanced).write_to(&mut self.out, strip)?;
                }
            }
            places.push(from as u32);
            lengths.push((self.out.len() - from) as u32);
            self.even();
        }
        self.longs(256, &[p.width]);
        self.longs(257, &[p.height]);
        self.shorts(258, &vec![p.wide as u16 * 8; usize::from(p.samples)]);
        self.shorts(
            259,
            &[match packing {
                TiffPacking::None => 1,
                TiffPacking::Lzw => 5,
                TiffPacking::Zip => 8,
            }],
        );
        self.longs(273, &places);
        self.shorts(277, &[p.samples]);
        self.longs(278, &[rows as u32]);
        self.longs(279, &lengths);
        self.shorts(284, &[1]);
        let format = if p.wide == 4 { 3 } else { 1 };
        self.shorts(339, &vec![format; usize::from(p.samples)]);
        Ok(())
    }

    fn even(&mut self) {
        if self.out.len() % 2 == 1 {
            self.out.push(0);
        }
    }

    pub fn finish(mut self) -> Result<Vec<u8>, IoError> {
        self.tags.sort_by_key(|t| t.0);
        let tags = std::mem::take(&mut self.tags);
        let mut list = Vec::new();
        list.extend((tags.len() as u16).to_be_bytes());
        for (id, kind, bytes) in tags {
            list.extend(id.to_be_bytes());
            list.extend((kind as u16).to_be_bytes());
            list.extend(((bytes.len() / kind.size()) as u32).to_be_bytes());
            if bytes.len() <= 4 {
                let mut own = bytes;
                own.resize(4, 0);
                list.extend(own);
            } else {
                list.extend((self.out.len() as u32).to_be_bytes());
                self.out.extend(bytes);
                self.even();
            }
        }
        list.extend([0; 4]);
        let at = u32::try_from(self.out.len()).map_err(|_| {
            IoError::Unsupported("the picture is too large for a TIFF, which ends at 4 GB".into())
        })?;
        self.out[4..8].copy_from_slice(&at.to_be_bytes());
        self.out.extend(list);
        Ok(self.out)
    }
}
