//! The menu groups table-driven filters are listed under.

/// Where the filter is listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Blur,
    Sharpen,
    Noise,
    Distort,
    Pixelate,
    Stylise,
    Render,
    /// The next four are groups of the Filter Gallery.
    Artistic,
    Strokes,
    Sketch,
    Texture,
    Other,
    /// Image > Adjustments: tone tools that need a neighbourhood, so they run
    /// as filters rather than adjustment layers.
    Adjust,
    /// Listed straight in the Filter menu, above the groups.
    Camera,
}

impl Group {
    /// The groups in the order the Filter menu lists them.
    pub const MENU: [Self; 7] = [
        Self::Blur,
        Self::Sharpen,
        Self::Noise,
        Self::Distort,
        Self::Pixelate,
        Self::Stylise,
        Self::Render,
    ];

    /// The groups that only the Filter Gallery has.
    pub const GALLERY: [Self; 4] = [Self::Artistic, Self::Strokes, Self::Sketch, Self::Texture];

    pub fn name(self) -> &'static str {
        match self {
            Self::Blur => "Blur",
            Self::Sharpen => "Sharpen",
            Self::Noise => "Noise",
            Self::Distort => "Distort",
            Self::Pixelate => "Pixelate",
            Self::Stylise => "Stylize",
            Self::Render => "Render",
            Self::Artistic => "Artistic",
            Self::Strokes => "Brush Strokes",
            Self::Sketch => "Sketch",
            Self::Texture => "Texture",
            Self::Other => "Other",
            Self::Adjust => "Adjustments",
            Self::Camera => "Camera and Lens",
        }
    }
}
