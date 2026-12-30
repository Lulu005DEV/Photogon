//! The sRGB transfer curve, used to move between linear light (OpenEXR and
//! Radiance files) and the encoded values Photogon stores.
//!
//! Both directions mirror around zero and continue past 1.0, so the highlights
//! of a 32-bit picture survive the trip.

/// Encoded sRGB to linear light.
pub fn srgb_to_linear(v: f32) -> f32 {
    let a = v.abs();
    let linear = if a <= 0.040_45 {
        a / 12.92
    } else {
        ((a + 0.055) / 1.055).powf(2.4)
    };
    linear.copysign(v)
}

/// Linear light to encoded sRGB.
pub fn linear_to_srgb(v: f32) -> f32 {
    let a = v.abs();
    let encoded = if a <= 0.003_130_8 {
        a * 12.92
    } else {
        1.055 * a.powf(1.0 / 2.4) - 0.055
    };
    encoded.copysign(v)
}

/// Converts the colour of a straight-alpha pixel from linear to encoded.
pub fn encode_pixel(p: [f32; 4]) -> [f32; 4] {
    [
        linear_to_srgb(p[0]),
        linear_to_srgb(p[1]),
        linear_to_srgb(p[2]),
        p[3],
    ]
}

/// Converts the colour of a straight-alpha pixel from encoded to linear.
pub fn decode_pixel(p: [f32; 4]) -> [f32; 4] {
    [
        srgb_to_linear(p[0]),
        srgb_to_linear(p[1]),
        srgb_to_linear(p[2]),
        p[3],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values() {
        assert!((srgb_to_linear(0.5) - 0.214_04).abs() < 1e-4);
        assert!((linear_to_srgb(0.18) - 0.4614).abs() < 1e-3);
        assert_eq!(srgb_to_linear(0.0), 0.0);
        assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn round_trip_beyond_the_unit_range() {
        for v in [-0.5, -0.01, 0.0, 0.002, 0.3, 1.0, 4.0, 60.0] {
            let back = srgb_to_linear(linear_to_srgb(v));
            assert!((back - v).abs() <= v.abs() * 1e-5 + 1e-7, "{v} -> {back}");
        }
    }
}
