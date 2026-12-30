//! Names, icons and keys of the tools.

use egui::Key;

use crate::icons::Icon;

macro_rules! tools {
    ($($name:ident, $label:literal, $icon:ident, $key:ident, $ready:literal;)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Tool {
            $($name),+
        }

        impl Tool {
            /// In tool-strip order.
            pub const ALL: &'static [Self] = &[$(Self::$name),+];

            pub fn label(self) -> &'static str {
                match self {
                    $(Self::$name => $label),+
                }
            }

            pub fn icon(self) -> Icon {
                match self {
                    $(Self::$name => Icon::$icon),+
                }
            }

            pub fn key(self) -> Option<Key> {
                match self {
                    $(Self::$name => Some(Key::$key)),+
                }
            }

            /// Tools that are not built yet are greyed out.
            pub fn available(self) -> bool {
                match self {
                    $(Self::$name => $ready),+
                }
            }
        }
    };
}

tools! {
    Move, "Move", Move, V, true;
    Artboard, "Artboard", Artboard, V, true;
    RectSelect, "Rectangular Marquee", RectSelect, M, true;
    EllipseSelect, "Elliptical Marquee", EllipseSelect, M, true;
    SingleRow, "Single Row Marquee", SingleRow, M, true;
    SingleColumn, "Single Column Marquee", SingleColumn, M, true;
    Lasso, "Lasso", Lasso, L, true;
    PolyLasso, "Polygonal Lasso", PolyLasso, L, true;
    MagneticLasso, "Magnetic Lasso", MagneticLasso, L, true;
    ObjectSelect, "Object Selection (basic)", ObjectSelect, W, true;
    QuickSelect, "Quick Selection (basic)", QuickSelect, W, true;
    SelectionBrush, "Selection Brush (basic)", SelectionBrush, W, true;
    Wand, "Magic Wand", Wand, W, true;
    Crop, "Crop", Crop, C, true;
    PerspectiveCrop, "Perspective Crop", PerspectiveCrop, C, true;
    Slice, "Slice", Slice, C, true;
    SliceSelect, "Slice Select", SliceSelect, C, true;
    Frame, "Frame", Frame, K, true;
    Eyedropper, "Eyedropper", Eyedropper, I, true;
    ColorSampler, "Color Sampler", ColorSampler, I, true;
    Ruler, "Ruler", Ruler, I, true;
    Note, "Note", Note, I, true;
    Count, "Count", Count, I, true;
    Brush, "Brush", Brush, B, true;
    Pencil, "Pencil", Pencil, B, true;
    Eraser, "Eraser", Eraser, E, true;
    BackgroundEraser, "Background Eraser", BackgroundEraser, E, true;
    MagicEraser, "Magic Eraser", MagicEraser, E, true;
    ColorReplace, "Color Replacement", ColorReplace, B, true;
    Stamp, "Clone Stamp", Stamp, S, true;
    PatternStamp, "Pattern Stamp", PatternStamp, S, true;
    SpotHeal, "Spot Healing Brush", SpotHeal, J, true;
    Remove, "Remove (basic)", Remove, J, true;
    Heal, "Healing Brush", Heal, J, true;
    Patch, "Patch", Patch, J, true;
    ContentMove, "Content-Aware Move (basic)", ContentMove, J, true;
    RedEye, "Red Eye", RedEye, J, true;
    Blur, "Blur", Blur, N, true;
    Sharpen, "Sharpen", Sharpen, N, true;
    Smudge, "Smudge", Smudge, N, true;
    Dodge, "Dodge", Dodge, O, true;
    Burn, "Burn", Burn, O, true;
    Sponge, "Sponge", Sponge, O, true;
    MixerBrush, "Mixer Brush", MixerBrush, B, true;
    HistoryBrush, "History Brush", HistoryBrush, Y, true;
    ArtHistoryBrush, "Art History Brush", ArtHistoryBrush, Y, true;
    AdjustBrush, "Adjustment Brush", AdjustBrush, K, true;
    Gradient, "Gradient", Gradient, G, true;
    Fill, "Paint Bucket", Fill, G, true;
    Text, "Type", Text, T, true;
    TypeMask, "Type Mask", TypeMask, T, true;
    VerticalText, "Vertical Type (basic)", VerticalText, T, true;
    VerticalTypeMask, "Vertical Type Mask (basic)", VerticalTypeMask, T, true;
    Rectangle, "Rectangle", ShapeRectangle, U, true;
    Ellipse, "Ellipse", ShapeEllipse, U, true;
    Triangle, "Triangle", ShapeTriangle, U, true;
    Polygon, "Polygon", ShapePolygon, U, true;
    Line, "Line", ShapeLine, U, true;
    CustomShape, "Custom Shape", Shape, U, true;
    Pen, "Pen", Pen, P, true;
    FreeformPen, "Freeform Pen", FreeformPen, P, true;
    CurvaturePen, "Curvature Pen (basic)", CurvaturePen, P, true;
    AddAnchor, "Add Anchor Point", AddAnchor, P, true;
    DeleteAnchor, "Delete Anchor Point", DeleteAnchor, P, true;
    ConvertPoint, "Convert Point", ConvertPoint, P, true;
    PathSelect, "Path Selection", PathSelect, A, true;
    DirectSelect, "Direct Selection", DirectSelect, A, true;
    Hand, "Hand", Hand, H, true;
    RotateView, "Rotate View (basic)", RotateView, R, true;
    Zoom, "Zoom", Zoom, Z, true;
}

impl Tool {
    /// Hand, Zoom and Rotate View change what is on screen, not the picture.
    pub fn moves_view(self) -> bool {
        matches!(self, Self::Hand | Self::Zoom | Self::RotateView)
    }
}
