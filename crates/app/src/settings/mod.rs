//! The settings file: preferences that survive a restart.

mod app;
mod export_kind;
pub mod formats;
mod guides;
mod keymap;
mod label;
pub mod legacy;
pub mod look;
pub mod menus;
pub mod panels;
mod paths;
pub mod styles;
mod toolbar;
pub mod typing;
mod upgrade;
pub mod view;
mod web;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use photogon_core::history::DEFAULT_LIMIT;
use serde::{Deserialize, Serialize};

pub use export_kind::{ExportKind, QuickExport};
pub use guides::GuideSettings;
pub use keymap::{Keymap, decode, encode, survives_saving};
pub use label::{keys, shortcut_text};
pub use look::LookPrefs;
pub use menus::MenuPrefs;
pub use paths::Config;
pub use toolbar::ToolbarPrefs;
pub use web::{PRESETS as WEB_PRESETS, WebKind, WebSettings};

use crate::tools::Options;
use crate::workspace::layout::Layout;
use crate::workspace::presets::Workspaces;

/// The smallest and largest interface size, and the step the commands take.
pub const SCALE_MIN: f32 = 0.75;
pub const SCALE_MAX: f32 = 2.0;
pub const SCALE_STEP: f32 = 0.125;

/// How many recently opened files are remembered to begin with, and the most
/// that Preferences allows.
pub const RECENT_MAX: usize = 20;
pub const RECENT_LIMIT: usize = 100;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Which changes of the defaults this file has been through; see
    /// `upgrade`. Files from before 0.4.1 do not have it.
    pub edition: u32,
    /// Theme, highlight, and what shows by itself.
    pub look: LookPrefs,
    /// Undo steps kept per document.
    pub history_limit: usize,
    /// Minutes between autosaves; 0 turns autosave off.
    pub autosave_minutes: u32,
    pub recent: Vec<PathBuf>,
    /// Shortcuts that differ from the defaults, by command name.
    pub shortcuts: BTreeMap<String, Vec<String>>,
    pub tools: Options,
    /// The tool that was in use, and the brush each tool last chose, by name.
    pub last_tool: String,
    pub tool_brushes: BTreeMap<String, String>,
    pub foreground: [u8; 4],
    pub background: [u8; 4],
    /// Layer styles saved from the Layer Style window.
    pub style_presets: Vec<styles::StylePreset>,
    /// What Make Default in Layer Style kept, one copy of each effect.
    pub effect_defaults: photogon_core::doc::LayerEffects,
    /// Rulers, guides, grid and snapping (0.2 Phase 9).
    pub guides: GuideSettings,
    /// Where each panel sits.
    #[serde(deserialize_with = "crate::workspace::layout_old::current")]
    pub layout: Layout,
    /// A panel opened from its icon closes when you click somewhere else.
    pub auto_collapse_icons: bool,
    /// Each panel's own options.
    pub panels: panels::PanelPrefs,
    /// How pictures are shown and moved around.
    pub view: view::ViewPrefs,
    /// What Save As and Save a Copy list.
    pub save_formats: formats::SaveFormats,
    /// What new text starts with.
    pub placeholder: typing::Placeholder,
    pub history_log: crate::history_log::LogPrefs,
    /// Working spaces and what to do with other profiles.
    pub color: crate::color_settings::ColorSettings,
    pub proofs: Vec<crate::color_settings::SavedProof>,
    /// Whether tools use trained models and offer to download them.
    pub models: crate::models::ModelPrefs,
    /// Whether Photogon looks for new versions of itself.
    pub updates: crate::updates::UpdatePrefs,
    /// Saved workspaces and the one in use.
    pub workspaces: Workspaces,
    /// Which tools the strip shows, in what order.
    pub toolbar: ToolbarPrefs,
    /// The layer style contours you keep, by name.
    pub contours: Vec<photogon_core::io::contours::Named>,
    /// Draw a cursor for each tool over the picture.
    pub tool_cursors: bool,
    /// Interface size, 1.0 being the size the system suggests.
    pub ui_scale: f32,
    /// Options bar presets, by tool.
    pub tool_presets: crate::tools::tool_presets::Presets,
    /// Extra keys that choose a tool, by tool name.
    pub tool_keys: BTreeMap<String, String>,
    /// Commands hidden from the menus.
    pub menus: MenuPrefs,
    /// What Quick Export writes (0.2 Phase 10).
    pub quick_export: QuickExport,
    /// What Auto in Levels and Curves goes by.
    pub auto: photogon_core::adjust::auto_options::AutoOptions,
    /// How much memory pictures may take, and where the rest goes.
    pub memory: crate::memory::MemoryPrefs,
    /// The colors used last, the newest first.
    pub recent_colors: Vec<photogon_core::Rgba8>,
    /// Sizes used and kept in New Document.
    pub new_recent: Vec<crate::dialogs::SavedSize>,
    pub new_saved: Vec<crate::dialogs::SavedSize>,
    /// What Save for Web was last set to.
    pub web: WebSettings,
    /// Recorded actions (0.2 Phase 10). Ones this version cannot read are left out.
    #[serde(deserialize_with = "upgrade::lenient_actions")]
    pub actions: Vec<photogon_core::automate::Action>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            edition: upgrade::EDITION,
            look: LookPrefs::default(),
            history_limit: DEFAULT_LIMIT,
            autosave_minutes: 5,
            recent: Vec::new(),
            shortcuts: BTreeMap::new(),
            tools: Options::default(),
            last_tool: String::new(),
            tool_brushes: BTreeMap::new(),
            foreground: photogon_core::color::BLACK,
            background: photogon_core::color::WHITE,
            style_presets: Vec::new(),
            effect_defaults: Default::default(),
            guides: GuideSettings::default(),
            layout: Layout::default(),
            auto_collapse_icons: true,
            panels: Default::default(),
            view: Default::default(),
            save_formats: Default::default(),
            placeholder: Default::default(),
            color: Default::default(),
            proofs: Vec::new(),
            models: Default::default(),
            updates: Default::default(),
            history_log: Default::default(),
            workspaces: Workspaces::default(),
            toolbar: ToolbarPrefs::default(),
            contours: Vec::new(),
            tool_cursors: true,
            ui_scale: 1.0,
            tool_presets: Default::default(),
            tool_keys: BTreeMap::new(),
            menus: MenuPrefs::default(),
            quick_export: QuickExport::default(),
            auto: Default::default(),
            memory: Default::default(),
            recent_colors: Vec::new(),
            new_recent: Vec::new(),
            new_saved: Vec::new(),
            web: Default::default(),
            actions: Vec::new(),
        }
    }
}

impl Settings {
    /// Reads the settings file. A missing file means defaults. A damaged one is
    /// set aside as `settings.json.bad` (so nothing is lost) and the second
    /// value says so.
    pub fn load(config: &Config) -> (Self, Option<String>) {
        let file = config.settings_file();
        let Ok(text) = std::fs::read_to_string(&file) else {
            return (Self::default(), None);
        };
        match upgrade::read(&text) {
            Ok(settings) => (settings.sanitised(), None),
            Err(_) => {
                let _ = std::fs::rename(&file, file.with_extension("json.bad"));
                let note = "Your settings file could not be read, so the defaults are in use. \
                            The old file was kept as settings.json.bad.";
                (Self::default(), Some(note.to_owned()))
            }
        }
    }

    /// Keeps values in the ranges the interface can show.
    pub fn sanitised(mut self) -> Self {
        self.history_limit = self.history_limit.clamp(5, 1000);
        self.autosave_minutes = self.autosave_minutes.min(120);
        self.quick_export.quality = self.quick_export.quality.clamp(1, 100);
        self.view.recent_max = self.view.recent_max.min(RECENT_LIMIT);
        self.recent.truncate(self.view.recent_max);
        self.ui_scale = if self.ui_scale.is_finite() {
            self.ui_scale.clamp(SCALE_MIN, SCALE_MAX)
        } else {
            1.0
        };
        self.layout = self.layout.sanitised();
        self.memory = std::mem::take(&mut self.memory).sanitised();
        self.workspaces = std::mem::take(&mut self.workspaces).sanitised();
        self.toolbar = std::mem::take(&mut self.toolbar).sanitised();
        self.menus = std::mem::take(&mut self.menus).sanitised();
        self
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Writes the file through a temporary one, so a crash cannot truncate it.
    pub fn save(&self, config: &Config) -> std::io::Result<()> {
        let file = config.settings_file();
        write_replacing(&file, self.to_json().as_bytes())
    }

    /// Puts a file at the top of the recent list.
    pub fn remember(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_owned());
        self.recent.truncate(self.view.recent_max);
    }
}

/// Writes `bytes` to `path` via a neighbouring temporary file.
pub fn write_replacing(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, path)
}
