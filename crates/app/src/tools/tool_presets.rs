//! Options bar presets: a tool's settings saved under a name and brought
//! back later. A preset keeps only the settings that tool uses, so choosing
//! one never changes another tool's settings.

use std::collections::BTreeMap;

use photogon_core::paint::Scope;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Options, Tool};

/// Most presets kept per tool; the oldest is dropped past this.
pub const MAX_PER_TOOL: usize = 24;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolPreset {
    pub name: String,
    /// The saved fields of `Options`, by their names in the settings file.
    pub values: Map<String, Value>,
}

/// Presets by tool name.
pub type Presets = BTreeMap<String, Vec<ToolPreset>>;

const SELECT: [&str; 4] = ["select_op", "feather", "anti_alias", "pick"];

/// The fields of `Options` a tool's options bar changes. Empty when the bar
/// holds nothing worth saving.
pub fn fields(tool: Tool) -> &'static [&'static str] {
    use Tool as T;
    match tool {
        T::Brush => &["brush"],
        T::Pencil => &["pencil"],
        T::Eraser => &["eraser", "erasers"],
        T::BackgroundEraser | T::MagicEraser | T::ColorReplace => &["erasers"],
        T::Blur
        | T::Sharpen
        | T::Smudge
        | T::Dodge
        | T::Burn
        | T::Sponge
        | T::MixerBrush
        | T::SpotHeal
        | T::Remove => &["touch"],
        T::HistoryBrush | T::ArtHistoryBrush => &["history"],
        T::Stamp => &["stamp", "clone_aligned", "clone_scope"],
        T::Heal => &["heal", "heal_mode", "clone_aligned", "clone_scope"],
        T::PatternStamp => &["pattern_brush", "pattern", "pattern_aligned"],
        T::Patch | T::ContentMove => &["carry"],
        T::RedEye => &["red_eye"],
        T::Fill => &[
            "flood",
            "fill_opacity",
            "fill_blend",
            "fill_anti_alias",
            "fill_pattern",
            "pattern",
            "pattern_scale",
        ],
        T::Gradient => &[
            "gradient_shape",
            "gradient_fade",
            "gradient_reverse",
            "gradient_opacity",
            "gradient_ramp",
            "gradient_dither",
            "gradient_blend",
            "gradient_classic",
        ],
        T::Eyedropper => &["sample_size", "sample_scope", "sample_ring"],
        T::Move => &["move_auto_select", "move_auto_group"],
        T::Crop => &["crop", "crop_delete"],
        T::Slice | T::SliceSelect => &["slices"],
        T::Text | T::TypeMask | T::VerticalText | T::VerticalTypeMask => &["text"],
        T::Rectangle
        | T::Ellipse
        | T::Triangle
        | T::Polygon
        | T::Line
        | T::CustomShape
        | T::Pen
        | T::FreeformPen
        | T::CurvaturePen => &["shape"],
        T::RectSelect
        | T::EllipseSelect
        | T::SingleRow
        | T::SingleColumn
        | T::Lasso
        | T::PolyLasso
        | T::MagneticLasso
        | T::QuickSelect
        | T::SelectionBrush
        | T::ObjectSelect => &SELECT,
        T::Wand => &["select_op", "sample_size", "anti_alias", "wand"],
        _ => &[],
    }
}

pub(super) fn as_object(options: &Options) -> Map<String, Value> {
    match serde_json::to_value(options) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

/// The tool's current settings, under `name`.
pub fn capture(tool: Tool, options: &Options, name: &str) -> ToolPreset {
    let all = as_object(options);
    let values = fields(tool)
        .iter()
        .filter_map(|&f| all.get(f).map(|v| (f.to_owned(), v.clone())))
        .collect();
    ToolPreset {
        name: name.to_owned(),
        values,
    }
}

/// A preset from 0.2 in today's terms: the tick boxes for all layers became
/// a choice of layers, and Heal got a brush of its own.
pub fn modern(values: &Map<String, Value>) -> Map<String, Value> {
    let mut out = values.clone();
    super::tool_presets_old::shape_options(&mut out);
    for (old, new) in [
        ("sample_all_layers", "sample_scope"),
        ("clone_all_layers", "clone_scope"),
    ] {
        let Some(Value::Bool(all)) = out.remove(old) else {
            continue;
        };
        let scope = if all { Scope::PICTURE } else { Scope::LAYER };
        if let Ok(value) = serde_json::to_value(scope) {
            out.insert(new.to_owned(), value);
        }
        if let Some(brush) = out.get("stamp").cloned() {
            out.insert("heal".to_owned(), brush);
        }
    }
    out
}

/// Puts a preset's settings into `options`. The settings stay as they were
/// (and `false` comes back) if the preset no longer fits, for example after
/// a file from another version.
pub fn apply(preset: &ToolPreset, options: &mut Options) -> bool {
    let mut all = as_object(options);
    all.extend(modern(&preset.values));
    match serde_json::from_value::<Options>(Value::Object(all)) {
        Ok(next) => {
            *options = next;
            true
        }
        Err(_) => false,
    }
}

/// The tool's settings as they are when Photogon is new.
pub fn factory(tool: Tool) -> ToolPreset {
    capture(tool, &Options::default(), "Factory settings")
}

/// Adds or replaces a preset by name. Blank names are refused.
pub fn save(presets: &mut Presets, tool: Tool, preset: ToolPreset) -> bool {
    if preset.name.trim().is_empty() || fields(tool).is_empty() {
        return false;
    }
    let list = presets.entry(tool.label().to_owned()).or_default();
    match list.iter_mut().find(|p| p.name == preset.name) {
        Some(old) => *old = preset,
        None => {
            list.push(preset);
            if list.len() > MAX_PER_TOOL {
                list.remove(0);
            }
        }
    }
    true
}

pub fn delete(presets: &mut Presets, tool: Tool, name: &str) {
    if let Some(list) = presets.get_mut(tool.label()) {
        list.retain(|p| p.name != name);
        if list.is_empty() {
            presets.remove(tool.label());
        }
    }
}

pub fn of(presets: &Presets, tool: Tool) -> &[ToolPreset] {
    presets.get(tool.label()).map_or(&[], Vec::as_slice)
}
