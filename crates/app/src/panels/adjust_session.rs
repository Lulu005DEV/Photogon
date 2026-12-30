//! What an adjustment's controls remember besides the settings themselves:
//! which channel or colour is being edited, the tool in use on the picture,
//! and the small picture Replace Color samples.

use egui::Pos2;
use photogon_core::Document;
use photogon_core::adjust::Stats;
use photogon_core::adjust::dropper::Tone;
use photogon_core::adjust::hue_limits::Reach;
use photogon_core::adjust::on_image::Hold;
use photogon_core::mode::ColorMode;

use crate::canvas::on_screen::Colors;
use crate::dialogs::preview::{Preview, ViewMode};

/// What a click on the picture does while an adjustment is being set up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// This pixel becomes black, mid gray or white.
    Tone(Tone),
    /// This hue sets, widens or narrows the color range being edited.
    Range(Reach),
    /// This pixel becomes gray, by white balance.
    Balance,
    /// Dragging changes the curve, hue range or slider of this color.
    Hand,
}

/// A drag on the picture with the on-image tool.
pub struct Grab {
    pub hold: Hold,
    pub from: Pos2,
}

/// A curve point being dragged: the other points, and where it belongs.
pub struct Held {
    pub others: Vec<(u8, u8)>,
    pub at: usize,
}

pub struct Session {
    /// The names of the picture's channels, all of them together first.
    pub channels: &'static [&'static str],
    /// The channel, output channel or colour range being edited.
    pub channel: usize,
    /// The picture to click on, for Replace Color.
    pub picture: Option<Preview>,
    pub pick: Option<Pick>,
    /// Black & White's Auto was pressed; it needs `picture` for it.
    pub mix: bool,
    /// What the Auto button of Levels and Curves goes by.
    pub auto: super::auto_options::Auto,
    pub grab: Option<Grab>,
    /// The chosen point of the curve on show.
    pub point: Option<usize>,
    pub held: Option<Held>,
    /// Where the pencil last drew on the curve.
    pub drew: Option<(u8, u8)>,
    /// The color under the pointer while the on-image tool is over the
    /// picture.
    pub under: Option<[f32; 3]>,
    /// What went wrong the last time, if anything.
    pub note: String,
    /// The Load… button was pressed; whoever owns the file dialog answers.
    pub load: bool,
    /// Pictures Match Color can take colours from, by name.
    pub sources: Vec<(String, Stats)>,
    pub source: usize,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            channels: ColorMode::Rgb.channel_names(),
            channel: 0,
            picture: None,
            pick: None,
            mix: false,
            auto: Default::default(),
            grab: None,
            point: None,
            held: None,
            drew: None,
            under: None,
            note: String::new(),
            load: false,
            sources: Vec::new(),
            source: 0,
        }
    }
}

impl Session {
    /// The picture is in this mode.
    pub fn is_in(&mut self, mode: &ColorMode) {
        self.channels = mode.channel_names();
    }

    /// Something was pressed that needs the picture's pixels.
    pub fn wants_picture(&self) -> bool {
        self.mix || self.auto.wanted
    }

    /// Makes the sampling picture from `doc` (the picture before the
    /// adjustment, so samples are not of the preview).
    pub fn show_picture(&mut self, doc: &Document, colors: &Colors) {
        if self.picture.is_none() {
            let mut picture = Preview::new(doc, colors);
            picture.mode = ViewMode::Selection;
            self.picture = Some(picture);
        }
    }

    /// The colour clicked on the picture, as 0 to 255 per channel.
    pub fn sample(&mut self, ui: &mut egui::Ui, mask: &[u8]) -> Option<[u8; 3]> {
        let picture = self.picture.as_mut()?;
        let ((x, y), _) = picture.show(ui, mask)?;
        Some(
            picture
                .image
                .at(x, y)
                .map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8),
        )
    }

    /// Shows another channel; no point of it is chosen yet.
    pub fn show_channel(&mut self, channel: usize) {
        if self.channel != channel {
            self.channel = channel;
            (self.point, self.held) = (None, None);
        }
    }
}
