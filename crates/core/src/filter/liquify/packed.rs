//! Long lists of numbers in a file as one string: 32-bit floats, deflated,
//! in base 64. Lists of plain numbers are read too.

use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use serde::de::Error as _;
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serializer};

const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// The most numbers a file may hold in one list.
const MOST: u64 = 1 << 24;

/// What a list may hold.
pub trait Item: Sized + Copy {
    const N: usize;
    fn put(self, out: &mut Vec<u8>);
    fn take(from: &[f32]) -> Self;
}

impl Item for f32 {
    const N: usize = 1;
    fn put(self, out: &mut Vec<u8>) {
        out.extend(self.to_le_bytes());
    }
    fn take(from: &[f32]) -> Self {
        from[0]
    }
}

impl Item for [f32; 2] {
    const N: usize = 2;
    fn put(self, out: &mut Vec<u8>) {
        self.into_iter().for_each(|v| v.put(out));
    }
    fn take(from: &[f32]) -> Self {
        [from[0], from[1]]
    }
}

/// Bytes, deflated, as text.
pub fn text(raw: &[u8]) -> std::io::Result<String> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    let bytes = z.write_all(raw).and_then(|()| z.finish())?;
    let mut text = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for part in bytes.chunks(3) {
        let n = part.iter().fold(0u32, |a, b| a << 8 | u32::from(*b)) << (8 * (3 - part.len()));
        for k in 0..=part.len() {
            text.push(char::from(SIGNS[(n >> (18 - 6 * k) & 63) as usize]));
        }
    }
    Ok(text)
}

/// The bytes back from the text.
pub fn bytes(text: &str) -> Result<Vec<u8>, String> {
    let mut places = [u8::MAX; 256];
    for (i, s) in SIGNS.iter().enumerate() {
        places[usize::from(*s)] = i as u8;
    }
    let mut bytes = Vec::with_capacity(text.len() * 3 / 4);
    let (mut held, mut bits) = (0u32, 0);
    for c in text.bytes() {
        let v = places[usize::from(c)];
        if v == u8::MAX {
            return Err("not base 64".to_owned());
        }
        held = held << 6 | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    let mut raw = Vec::new();
    let mut z = ZlibDecoder::new(&bytes[..]).take(MOST * 4);
    z.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    Ok(raw)
}

pub fn serialize<T: Item, S: Serializer>(list: &[T], to: S) -> Result<S::Ok, S::Error> {
    let mut raw = Vec::with_capacity(list.len() * 4 * T::N);
    list.iter().for_each(|v| v.put(&mut raw));
    to.serialize_str(&text(&raw).map_err(S::Error::custom)?)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Stored<T> {
    Text(String),
    Plain(Vec<T>),
}

pub fn deserialize<'de, T, D>(from: D) -> Result<Vec<T>, D::Error>
where
    T: Item + Deserialize<'de>,
    D: Deserializer<'de>,
{
    let text = match Stored::deserialize(from)? {
        Stored::Plain(list) => return Ok(list),
        Stored::Text(text) => text,
    };
    let raw = bytes(&text).map_err(D::Error::custom)?;
    let numbers: Vec<f32> = raw
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .map(|v| if v.is_finite() { v } else { 0.0 })
        .collect();
    Ok(numbers.chunks_exact(T::N).map(T::take).collect())
}
