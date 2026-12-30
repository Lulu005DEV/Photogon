//! What Save for Web (Legacy) was last set to.

use photogon_core::Rgba8;
use photogon_core::io::{ExportFormat, JpegStyle, MetaKeep, Options, PngLevel};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WebKind {
    Gif,
    #[default]
    Jpeg,
    /// With a palette of at most 256 colors.
    Png8,
    Png24,
}

impl WebKind {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Gif, "GIF"),
        (Self::Jpeg, "JPEG"),
        (Self::Png8, "PNG-8"),
        (Self::Png24, "PNG-24"),
    ];

    /// It has a table of colors.
    pub fn table(self) -> bool {
        matches!(self, Self::Gif | Self::Png8)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebSettings {
    pub kind: WebKind,
    /// 0 to 100, for JPEG.
    pub quality: u8,
    pub progressive: bool,
    pub optimized: bool,
    pub colors: u16,
    pub dither: bool,
    pub transparency: bool,
    pub matte: Rgba8,
    pub srgb: bool,
    pub profile: bool,
    pub metadata: MetaKeep,
}

impl Default for WebSettings {
    fn default() -> Self {
        Self {
            kind: WebKind::Jpeg,
            quality: 60,
            progressive: false,
            optimized: true,
            colors: 256,
            dither: true,
            transparency: true,
            matte: [255; 4],
            srgb: true,
            profile: false,
            metadata: MetaKeep::Contact,
        }
    }
}

/// The starting points in the Preset list.
pub const PRESETS: [(&str, WebKind, u8, u16, bool); 12] = [
    ("GIF 128 Dithered", WebKind::Gif, 60, 128, true),
    ("GIF 128 No Dither", WebKind::Gif, 60, 128, false),
    ("GIF 64 Dithered", WebKind::Gif, 60, 64, true),
    ("GIF 64 No Dither", WebKind::Gif, 60, 64, false),
    ("GIF 32 Dithered", WebKind::Gif, 60, 32, true),
    ("GIF 32 No Dither", WebKind::Gif, 60, 32, false),
    ("JPEG High", WebKind::Jpeg, 60, 256, true),
    ("JPEG Medium", WebKind::Jpeg, 30, 256, true),
    ("JPEG Low", WebKind::Jpeg, 10, 256, true),
    ("JPEG Maximum", WebKind::Jpeg, 100, 256, true),
    ("PNG-8 128 Dithered", WebKind::Png8, 60, 128, true),
    ("PNG-24", WebKind::Png24, 60, 256, true),
];

impl WebSettings {
    pub fn use_preset(&mut self, at: usize) {
        if let Some(&(_, kind, quality, colors, dither)) = PRESETS.get(at) {
            (self.kind, self.quality) = (kind, quality);
            (self.colors, self.dither) = (colors, dither);
        }
    }

    /// The preset these settings match, if there is one.
    pub fn preset(&self) -> Option<&'static str> {
        let same = |p: &&(&str, WebKind, u8, u16, bool)| {
            p.1 == self.kind
                && (self.kind != WebKind::Jpeg || p.2 == self.quality)
                && (!self.kind.table() || (p.3, p.4) == (self.colors, self.dither))
        };
        PRESETS.iter().find(same).map(|p| p.0)
    }

    pub fn format(&self) -> ExportFormat {
        match self.kind {
            WebKind::Gif => ExportFormat::Gif,
            WebKind::Jpeg => ExportFormat::Jpeg(self.quality.clamp(1, 100)),
            WebKind::Png8 | WebKind::Png24 => ExportFormat::Png,
        }
    }

    pub fn options(&self) -> Options {
        Options {
            metadata: self.metadata,
            transparency: self.transparency && self.kind != WebKind::Jpeg,
            matte: self.matte,
            srgb: self.srgb,
            profile: self.profile,
            jpeg: match (self.progressive, self.optimized) {
                (true, _) => JpegStyle::Progressive,
                (false, true) => JpegStyle::Optimized,
                (false, false) => JpegStyle::Standard,
            },
            png: PngLevel::Small,
            smaller: self.kind == WebKind::Png8,
            colors: self.colors,
            dither: self.dither,
            ..Options::default()
        }
    }
}
