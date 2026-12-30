//! How pictures are shown and moved around: zooming, the checkerboard,
//! cursors, and the colours of guides and the grid.

use photogon_core::cms::QuickMaskLook;
use photogon_core::units::Unit;
use serde::{Deserialize, Serialize};

/// The squares that show through transparent pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckerSize {
    None,
    Small,
    #[default]
    Medium,
    Large,
}

impl CheckerSize {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::None, "None"),
        (Self::Small, "Small"),
        (Self::Medium, "Medium"),
        (Self::Large, "Large"),
    ];

    /// The side of one square, in points. None is one flat colour.
    pub fn points(self) -> f32 {
        match self {
            Self::Small => 4.0,
            Self::None | Self::Medium => 8.0,
            Self::Large => 16.0,
        }
    }
}

/// Named pairs of colours for the checkerboard.
pub const CHECKER_COLORS: [(&str, [[u8; 3]; 2]); 6] = [
    ("Light", [[255; 3], [204; 3]]),
    ("Medium", [[205; 3], [160; 3]]),
    ("Dark", [[102; 3], [51; 3]]),
    ("Red", [[255, 220, 220], [255, 180, 180]]),
    ("Green", [[215, 245, 215], [170, 225, 170]]),
    ("Blue", [[220, 230, 255], [180, 200, 255]]),
];

/// What the pointer looks like with a painting tool.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaintCursor {
    /// The tool's icon.
    Standard,
    /// A crosshair.
    Precise,
    /// A ring the size of the brush.
    #[default]
    BrushTip,
}

/// How big font names are drawn in the font lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FontPreview {
    None,
    Small,
    #[default]
    Medium,
    Large,
    Huge,
}

impl FontPreview {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::None, "None"),
        (Self::Small, "Small"),
        (Self::Medium, "Medium"),
        (Self::Large, "Large"),
        (Self::Huge, "Huge"),
    ];

    /// Letter height in points, or `None` for no previews.
    pub fn points(self) -> Option<f32> {
        match self {
            Self::None => None,
            Self::Small => Some(13.0),
            Self::Medium => Some(18.0),
            Self::Large => Some(26.0),
            Self::Huge => Some(38.0),
        }
    }
}

/// Where the box of numbers sits beside the pointer during a drag.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadoutSpot {
    Never,
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

impl ReadoutSpot {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Never, "Never"),
        (Self::TopLeft, "Top Left"),
        (Self::TopRight, "Top Right"),
        (Self::BottomLeft, "Bottom Left"),
        (Self::BottomRight, "Bottom Right"),
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewPrefs {
    /// The plain scroll wheel zooms instead of scrolling.
    pub wheel_zooms: bool,
    /// Asks Windows Ink how a pen leans and is turned.
    pub pen_lean: bool,
    /// Zoom commands glide to the new size.
    pub animated_zoom: bool,
    /// The picture can be scrolled past its edges.
    pub overscroll: bool,
    pub checker_size: CheckerSize,
    pub checker_colors: [[u8; 3]; 2],
    pub gamut_mark: [u8; 3],
    pub guide_color: [u8; 3],
    pub grid_color: [u8; 3],
    pub slice_color: [u8; 3],
    pub paint_cursor: PaintCursor,
    /// A small dot in the middle of the brush ring.
    pub crosshair_in_tip: bool,
    /// Other tools show a crosshair without their icon.
    pub precise_cursor: bool,
    /// The unit the size dialogs and New start with.
    pub dialog_unit: Unit,
    /// The unit of font sizes, line spacing and baseline shifts.
    pub type_unit: Unit,
    pub font_preview: FontPreview,
    /// Straight quotes become curly ones while typing on the picture.
    pub smart_quotes: bool,
    /// How many files Open Recent remembers.
    pub recent_max: usize,
    /// The filters of the Filter Gallery are in the Filter menu as well.
    pub gallery_names: bool,
    /// Save As offers every kind of file, not only those with layers.
    pub legacy_save_as: bool,
    /// What Quick Mask looks like.
    pub quick_mask: QuickMaskLook,
    /// Sizes, distances and angles beside the pointer.
    pub readout: ReadoutSpot,
}

impl Default for ViewPrefs {
    fn default() -> Self {
        Self {
            wheel_zooms: false,
            pen_lean: true,
            animated_zoom: true,
            overscroll: false,
            checker_size: CheckerSize::default(),
            checker_colors: CHECKER_COLORS[1].1,
            gamut_mark: [128; 3],
            guide_color: [0x2e, 0xc4, 0xff],
            grid_color: [255; 3],
            slice_color: [60, 190, 235],
            paint_cursor: PaintCursor::default(),
            crosshair_in_tip: true,
            precise_cursor: false,
            dialog_unit: Unit::Pixels,
            type_unit: Unit::Points,
            font_preview: FontPreview::default(),
            smart_quotes: true,
            recent_max: super::RECENT_MAX,
            gallery_names: false,
            legacy_save_as: false,
            quick_mask: QuickMaskLook::default(),
            readout: ReadoutSpot::default(),
        }
    }
}
