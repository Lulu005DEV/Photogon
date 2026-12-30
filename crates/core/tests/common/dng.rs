//! A hand-made DNG file for the RAW tests: a little-endian TIFF with
//! uncompressed 16-bit data. The values are chosen by the test, so the tests
//! check the arithmetic and not any real camera.

/// One TIFF tag with its values.
pub enum V {
    Byte(Vec<u8>),
    Ascii(&'static str),
    Short(Vec<u16>),
    Long(Vec<u32>),
    Rational(Vec<(u32, u32)>),
    SRational(Vec<(i32, i32)>),
}

/// What the synthetic file holds.
pub struct Spec {
    pub width: u32,
    pub height: u32,
    /// Colour filter pattern, 0 red, 1 green, 2 blue.
    pub pattern: [u8; 4],
    pub black: u16,
    pub white: u16,
    /// Camera neutral (what white looks like to the sensor).
    pub neutral: Option<[(u32, u32); 3]>,
    /// XYZ to camera matrix.
    pub matrix: [f64; 9],
    /// `ActiveArea`: top, left, bottom, right.
    pub area: Option<[u32; 4]>,
    pub orientation: u16,
    /// The sensor value at every site.
    pub value: Box<dyn Fn(u32, u32, u8) -> u16>,
}

pub const XYZ_TO_SRGB: [f64; 9] = [
    3.240_97, -1.537_383, -0.498_611, -0.969_244, 1.875_968, 0.041_555, 0.055_630, -0.203_977,
    1.056_972,
];

impl Spec {
    pub fn flat(value: u16) -> Self {
        Self {
            width: 16,
            height: 12,
            pattern: [0, 1, 1, 2],
            black: 0,
            white: 65535,
            neutral: Some([(1, 1); 3]),
            matrix: XYZ_TO_SRGB,
            area: None,
            orientation: 1,
            value: Box::new(move |_, _, _| value),
        }
    }
}

/// A little-endian DNG with uncompressed 16-bit data.
pub fn dng(spec: &Spec) -> Vec<u8> {
    let mut pixels = Vec::new();
    for y in 0..spec.height {
        for x in 0..spec.width {
            let colour = spec.pattern[((y % 2) * 2 + x % 2) as usize];
            pixels.extend_from_slice(&(spec.value)(x, y, colour).to_le_bytes());
        }
    }
    let mut tags: Vec<(u16, V)> = vec![
        (254, V::Long(vec![0])),
        (256, V::Long(vec![spec.width])),
        (257, V::Long(vec![spec.height])),
        (258, V::Short(vec![16])),
        (259, V::Short(vec![1])),
        (262, V::Short(vec![32803])),
        (271, V::Ascii("Photogon")),
        (272, V::Ascii("Synthetic")),
        (273, V::Long(vec![8])),
        (274, V::Short(vec![spec.orientation])),
        (277, V::Short(vec![1])),
        (278, V::Long(vec![spec.height])),
        (279, V::Long(vec![pixels.len() as u32])),
        (33421, V::Short(vec![2, 2])),
        (33422, V::Byte(spec.pattern.to_vec())),
        (50706, V::Byte(vec![1, 4, 0, 0])),
        (50714, V::Short(vec![spec.black])),
        (50717, V::Short(vec![spec.white])),
        (
            50721,
            V::SRational(
                spec.matrix
                    .iter()
                    .map(|v| ((v * 10000.0) as i32, 10000))
                    .collect(),
            ),
        ),
    ];
    if let Some(n) = spec.neutral {
        tags.push((50728, V::Rational(n.to_vec())));
    }
    if let Some(a) = spec.area {
        tags.push((50829, V::Long(a.to_vec())));
    }
    tags.sort_by_key(|t| t.0);
    let mut out = b"II*\0\x08\0\0\0".to_vec();
    out.extend_from_slice(&pixels);
    if out.len() % 2 == 1 {
        out.push(0);
    }
    let ifd = out.len();
    let mut extra = Vec::new();
    let extra_start = ifd + 2 + tags.len() * 12 + 4;
    let mut entries = Vec::new();
    for (tag, value) in &tags {
        let (kind, count, bytes): (u16, u32, Vec<u8>) = match value {
            V::Byte(v) => (1, v.len() as u32, v.clone()),
            V::Ascii(s) => (2, s.len() as u32 + 1, [s.as_bytes(), &[0]].concat()),
            V::Short(v) => (
                3,
                v.len() as u32,
                v.iter().flat_map(|x| x.to_le_bytes()).collect(),
            ),
            V::Long(v) => (
                4,
                v.len() as u32,
                v.iter().flat_map(|x| x.to_le_bytes()).collect(),
            ),
            V::Rational(v) => (
                5,
                v.len() as u32,
                v.iter()
                    .flat_map(|(a, b)| [a.to_le_bytes(), b.to_le_bytes()].concat())
                    .collect(),
            ),
            V::SRational(v) => (
                10,
                v.len() as u32,
                v.iter()
                    .flat_map(|(a, b)| [a.to_le_bytes(), b.to_le_bytes()].concat())
                    .collect(),
            ),
        };
        entries.extend_from_slice(&tag.to_le_bytes());
        entries.extend_from_slice(&kind.to_le_bytes());
        entries.extend_from_slice(&count.to_le_bytes());
        if bytes.len() <= 4 {
            let mut inline = bytes.clone();
            inline.resize(4, 0);
            entries.extend_from_slice(&inline);
        } else {
            entries.extend_from_slice(&((extra_start + extra.len()) as u32).to_le_bytes());
            extra.extend_from_slice(&bytes);
            if extra.len() % 2 == 1 {
                extra.push(0);
            }
        }
    }
    out.extend_from_slice(&(tags.len() as u16).to_le_bytes());
    out.extend_from_slice(&entries);
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&extra);
    out[4..8].copy_from_slice(&(ifd as u32).to_le_bytes());
    out
}
