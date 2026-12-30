//! Settings that the options bar edits.

use photogon_core::doc::{AntiAlias, CharStyle, ParaStyle, TextSpec};
use photogon_core::paint::fill::FloodSettings;
use photogon_core::paint::gradient::GradientShape;
use photogon_core::paint::{BrushSettings, HealMode, Scope};
use photogon_core::select::SelectOp;

use super::shape_options::ShapeOptions;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub brush: BrushSettings,
    pub pencil: BrushSettings,
    pub eraser: BrushSettings,
    pub erasers: super::eraser_options::EraserOptions,
    pub touch: super::touch_up_options::TouchUpOptions,
    pub carry: super::carry::CarryOptions,
    /// The Frame tool draws ellipses.
    pub frame_round: bool,
    /// The size of the next artboard.
    pub board: super::board_parts::BoardSize,
    pub red_eye: super::red_eye::RedEyeOptions,
    pub slices: super::slicing::SliceOptions,
    pub history: super::history_options::HistoryOptions,
    /// Which picker the Color panel shows.
    pub picker: crate::panels::color_spaces::Picker,
    pub flood: FloodSettings,
    pub fill_opacity: f32,
    pub gradient_shape: GradientShape,
    /// Fade to transparent instead of to the background colour.
    pub gradient_fade: bool,
    pub gradient_reverse: bool,
    pub gradient_opacity: f32,
    /// A gradient of the person's own; `None` follows the two colours.
    pub gradient_ramp: Option<photogon_core::fill::ColorRamp>,
    pub gradient_dither: bool,
    /// Paint the gradient into the layer instead of making a fill layer.
    pub gradient_classic: bool,
    /// The Paint Bucket pours the chosen pattern instead of the colour.
    pub fill_pattern: bool,
    pub pattern: crate::patterns::PatternChoice,
    /// Percent of the tile's own size.
    pub pattern_scale: f32,
    pub fill_blend: photogon_core::blend::BlendMode,
    pub fill_anti_alias: bool,
    /// The Pattern Stamp keeps one pattern grid across strokes.
    pub pattern_aligned: bool,
    /// Paint the pattern in daubs of single colors.
    pub pattern_impressionist: bool,
    pub pattern_brush: BrushSettings,
    pub gradient_blend: photogon_core::blend::BlendMode,
    pub sample_size: i32,
    /// The layers the Eyedropper looks at.
    pub sample_scope: Scope,
    /// Show the old and new color around the pointer while sampling.
    pub sample_ring: bool,
    /// Move picks the layer under the pointer.
    pub move_auto_select: bool,
    /// Auto-Select picks the outermost group around the layer.
    pub move_auto_group: bool,
    /// A click with the Zoom tool zooms out.
    pub zoom_out: bool,
    pub transform: crate::transforming::TransformOptions,
    /// Select and Mask, when it was told to remember.
    pub refine: crate::refining::Prefs,
    pub crop_delete: bool,
    pub crop: super::crop_options::CropOptions,
    pub select_op: SelectOp,
    /// Softening radius applied to new selections.
    pub feather: f32,
    pub anti_alias: bool,
    pub wand: FloodSettings,
    /// Settings for new text.
    pub text: TextSpec,
    /// What new text has besides `text`: baseline, caps, OpenType and so on.
    pub text_chars: CharStyle,
    pub text_para: ParaStyle,
    pub shape: ShapeOptions,
    /// Brush used by the clone stamp.
    pub stamp: BrushSettings,
    pub heal: BrushSettings,
    pub heal_mode: HealMode,
    /// Keep the same source offset from one stroke to the next.
    pub clone_aligned: bool,
    /// The layers Clone Stamp and Healing Brush copy from.
    pub clone_scope: Scope,
    /// Width used by Stroke Path.
    pub path_width: f32,
    /// Marquee styles and the 0.2 selection tools.
    pub pick: super::pick::PickOptions,
}

impl Default for Options {
    fn default() -> Self {
        let soft = BrushSettings {
            size: 40.0,
            hardness: 0.5,
            ..BrushSettings::default()
        };
        Self {
            brush: BrushSettings::default(),
            pencil: BrushSettings::pencil(),
            eraser: BrushSettings {
                size: 40.0,
                ..BrushSettings::default()
            },
            erasers: super::eraser_options::EraserOptions::default(),
            touch: super::touch_up_options::TouchUpOptions::default(),
            frame_round: false,
            board: Default::default(),
            carry: super::carry::CarryOptions::default(),
            red_eye: super::red_eye::RedEyeOptions::default(),
            slices: super::slicing::SliceOptions::default(),
            history: super::history_options::HistoryOptions::default(),
            picker: crate::panels::color_spaces::Picker::default(),
            flood: FloodSettings::default(),
            fill_opacity: 1.0,
            gradient_shape: GradientShape::Linear,
            gradient_fade: false,
            gradient_reverse: false,
            gradient_opacity: 1.0,
            gradient_ramp: None,
            gradient_dither: true,
            gradient_classic: false,
            fill_pattern: false,
            pattern: crate::patterns::PatternChoice::default(),
            pattern_scale: 100.0,
            fill_blend: photogon_core::blend::BlendMode::Normal,
            fill_anti_alias: true,
            pattern_aligned: true,
            pattern_impressionist: false,
            pattern_brush: soft,
            gradient_blend: photogon_core::blend::BlendMode::Normal,
            sample_size: 1,
            sample_scope: Scope::PICTURE,
            sample_ring: true,
            move_auto_select: false,
            move_auto_group: false,
            zoom_out: false,
            transform: crate::transforming::TransformOptions::default(),
            refine: crate::refining::Prefs::default(),
            crop_delete: true,
            crop: super::crop_options::CropOptions::default(),
            select_op: SelectOp::Replace,
            feather: 0.0,
            anti_alias: true,
            wand: FloodSettings::default(),
            text: TextSpec {
                anti_alias: AntiAlias::Sharp,
                ..TextSpec::default()
            },
            text_chars: CharStyle::default(),
            text_para: ParaStyle::default(),
            shape: ShapeOptions::default(),
            stamp: soft,
            heal: soft,
            heal_mode: HealMode::default(),
            clone_aligned: true,
            clone_scope: Scope::LAYER,
            path_width: 4.0,
            pick: super::pick::PickOptions::default(),
        }
    }
}
