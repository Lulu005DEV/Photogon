//! Physical units for sizes, converted through the document's resolution.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Unit {
    Pixels,
    Inches,
    Centimetres,
    Millimetres,
    Points,
    Picas,
}

impl Unit {
    pub const ALL: [Self; 6] = [
        Self::Pixels,
        Self::Inches,
        Self::Centimetres,
        Self::Millimetres,
        Self::Points,
        Self::Picas,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Pixels => "Pixels",
            Self::Inches => "Inches",
            Self::Centimetres => "Centimeters",
            Self::Millimetres => "Millimeters",
            Self::Points => "Points",
            Self::Picas => "Picas",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Pixels => "px",
            Self::Inches => "in",
            Self::Centimetres => "cm",
            Self::Millimetres => "mm",
            Self::Points => "pt",
            Self::Picas => "pc",
        }
    }

    /// How many of this unit make one inch (`None` for pixels).
    fn per_inch(self) -> Option<f64> {
        match self {
            Self::Pixels => None,
            Self::Inches => Some(1.0),
            Self::Centimetres => Some(2.54),
            Self::Millimetres => Some(25.4),
            Self::Points => Some(72.0),
            Self::Picas => Some(6.0),
        }
    }

    /// A length in this unit as inches (`None` for pixels, which have no size).
    pub fn inches(self, value: f64) -> Option<f64> {
        self.per_inch().map(|per| value / per)
    }

    /// A length in this unit as pixels at `dpi`, rounded and at least 1.
    pub fn to_pixels(self, value: f64, dpi: f64) -> u32 {
        let px = match self.per_inch() {
            None => value,
            Some(per) => value / per * dpi,
        };
        px.round().clamp(1.0, f64::from(u32::MAX)) as u32
    }

    /// How many of this unit one pixel is at `dpi` (1 for pixels).
    pub fn per_pixel(self, dpi: f64) -> f64 {
        self.per_inch().map_or(1.0, |per| per / dpi)
    }

    /// A length in pixels as this unit at `dpi`.
    pub fn from_pixels(self, pixels: u32, dpi: f64) -> f64 {
        match self.per_inch() {
            None => f64::from(pixels),
            Some(per) => f64::from(pixels) / dpi * per,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_a4_sheet_at_300_dpi() {
        assert_eq!(Unit::Millimetres.to_pixels(210.0, 300.0), 2480);
        assert_eq!(Unit::Millimetres.to_pixels(297.0, 300.0), 3508);
    }

    #[test]
    fn units_agree_with_each_other() {
        let px = Unit::Inches.to_pixels(2.0, 150.0);
        assert_eq!(px, 300);
        assert!((Unit::Points.from_pixels(px, 150.0) - 144.0).abs() < 1e-9);
        assert!((Unit::Picas.from_pixels(px, 150.0) - 12.0).abs() < 1e-9);
        assert_eq!(Unit::Pixels.to_pixels(17.4, 300.0), 17);
    }

    #[test]
    fn one_pixel_in_each_unit() {
        assert_eq!(Unit::Pixels.per_pixel(300.0), 1.0);
        assert!((Unit::Inches.per_pixel(100.0) - 0.01).abs() < 1e-12);
        assert!((Unit::Millimetres.per_pixel(254.0) - 0.1).abs() < 1e-12);
    }

    #[test]
    fn lengths_never_collapse_to_zero() {
        assert_eq!(Unit::Millimetres.to_pixels(0.0, 72.0), 1);
    }
}
