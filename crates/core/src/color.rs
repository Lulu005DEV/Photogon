//! Colour types and conversions. Pixels are 8-bit straight-alpha RGBA.

pub type Rgba8 = [u8; 4];

pub const TRANSPARENT: Rgba8 = [0, 0, 0, 0];
pub const BLACK: Rgba8 = [0, 0, 0, 255];
pub const WHITE: Rgba8 = [255, 255, 255, 255];

#[inline]
pub fn to_f32([r, g, b, a]: Rgba8) -> [f32; 4] {
    let one = |v: u8| f32::from(v) / 255.0;
    [one(r), one(g), one(b), one(a)]
}

#[inline]
pub fn from_f32([r, g, b, a]: [f32; 4]) -> Rgba8 {
    [unit_to_u8(r), unit_to_u8(g), unit_to_u8(b), unit_to_u8(a)]
}

#[inline]
pub fn unit_to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Perceptual luminance (Rec. 601) of a colour in the 0..1 range.
pub fn luma(r: f32, g: f32, b: f32) -> f32 {
    0.3 * r + 0.59 * g + 0.11 * b
}

/// Hue, saturation and lightness, each in 0..1.
pub fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d <= f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(f32::EPSILON);
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, s.min(1.0), l)
}

pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h.rem_euclid(1.0) * 6.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    (r + m, g + m, b + m)
}

/// `#RRGGBB` for display.
pub fn to_hex(c: Rgba8) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// Parses `RRGGBB` or `#RRGGBB` into an opaque colour.
pub fn parse_hex(text: &str) -> Option<Rgba8> {
    let t = text.trim().trim_start_matches('#');
    if t.len() != 6 || !t.is_ascii() {
        return None;
    }
    let v = u32::from_str_radix(t, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8, 255])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_round_trip() {
        for c in [[1.0, 0.0, 0.0], [0.2, 0.7, 0.4], [0.5, 0.5, 0.5]] {
            let (h, s, l) = rgb_to_hsl(c[0], c[1], c[2]);
            let (r, g, b) = hsl_to_rgb(h, s, l);
            assert!((r - c[0]).abs() < 1e-5, "{c:?}");
            assert!((g - c[1]).abs() < 1e-5, "{c:?}");
            assert!((b - c[2]).abs() < 1e-5, "{c:?}");
        }
    }

    #[test]
    fn hex_round_trip() {
        assert_eq!(parse_hex("#E8873A"), Some([232, 135, 58, 255]));
        assert_eq!(to_hex([232, 135, 58, 255]), "#E8873A");
        assert_eq!(parse_hex("nope"), None);
    }
}
