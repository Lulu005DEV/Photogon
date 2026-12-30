//! What is open in the Camera Raw window: the pictures, their settings with
//! their own undo, and which tool is at work.

use std::sync::Arc;

use egui::{TextureHandle, pos2};
use photogon_core::LayerId;
use photogon_core::develop::settings::Crop;
use photogon_core::develop::{Block, Develop, Place, Plan, Warp};

use super::crop::CropWork;
use super::masks::MaskWork;
pub use super::photo::Photo;
use super::repairs::RepairWork;
use super::side::SideState;
use crate::canvas::on_screen::Colors;
use crate::canvas::view::View;

/// What the window is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Goal {
    /// The filter on a layer; or the settings of a smart filter that is
    /// there already.
    Layer {
        tab: u64,
        layer: LayerId,
        edits: Option<usize>,
    },
    /// Raw files on their way into the program.
    Raw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kit {
    Edit,
    Crop,
    Heal,
    RedEye,
    Mask,
    Presets,
    Snapshots,
    Zoom,
    Hand,
}

/// Something to click on the picture for, which goes before the tool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    White,
    Point,
    Guide,
    /// Dragging up and down on a color changes its curve or mixer slider.
    Curve,
    Mixer(usize),
}

/// How the pictures before and after are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Compare {
    #[default]
    Off,
    Beside,
    SplitAcross,
    Above,
    SplitDown,
}

impl Compare {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Off, "After only"),
        (Self::Beside, "Before and after side by side"),
        (Self::SplitAcross, "Before and after, split left and right"),
        (Self::Above, "Before above after"),
        (Self::SplitDown, "Before and after, split top and bottom"),
    ];
}

/// A part of the finished picture, as it was drawn last.
pub struct Part {
    pub texture: TextureHandle,
    pub block: Arc<Block>,
    /// Where it lies, at `scale`.
    pub rect: photogon_core::IRect,
    pub scale: f32,
    /// The settings it shows.
    pub of: Develop,
}

/// What is on screen of the picture before or after.
#[derive(Default)]
pub struct Shot {
    pub whole: Option<Part>,
    pub near: Option<Part>,
    pub plan: Option<Arc<Plan>>,
}

pub struct Session {
    pub goal: Goal,
    pub photos: Vec<Photo>,
    pub at: usize,
    /// How the canvas shows the picture these settings are for.
    pub colors: Colors,
    pub kit: Kit,
    pub pick: Option<Pick>,
    pub compare: Compare,
    /// Shows the picture before for a moment (P).
    pub before: bool,
    /// Marks what is clipped to black, and to white.
    pub clips: [bool; 2],
    pub vectors: bool,
    pub strip: bool,
    pub view: View,
    /// The whole picture is kept in view.
    pub fitted: bool,
    pub shots: [Shot; 2],
    pub scopes: super::scopes::Scopes,
    pub running: bool,
    /// A raw file is being read.
    pub reading: bool,
    /// The picture on screen was drawn in a hurry.
    pub rough: bool,
    /// What was asked for last.
    pub asked: Option<super::work::Want>,
    pub side: SideState,
    pub mask: MaskWork,
    pub repair: RepairWork,
    pub crop: CropWork,
    /// The start of a line being drawn on the picture, and where it is now.
    pub line: Option<[Place; 2]>,
    /// A color dragged on the picture: where it began and what was there.
    pub dragging: Option<(f32, [f32; 3], Develop)>,
    pub pressed: bool,
    /// The size the picture was laid out for.
    pub laid_out: (f32, f32),
    /// The color under the pointer.
    pub under: Option<[f32; 3]>,
}

impl Session {
    pub fn new(goal: Goal, photos: Vec<Photo>) -> Self {
        Self {
            strip: photos.len() > 1,
            goal,
            photos,
            at: 0,
            colors: Colors::default(),
            kit: Kit::Edit,
            pick: None,
            compare: Compare::Off,
            before: false,
            clips: [false; 2],
            vectors: false,
            view: View::new(100, 100),
            fitted: true,
            shots: Default::default(),
            scopes: Default::default(),
            running: false,
            reading: false,
            rough: false,
            asked: None,
            side: SideState::default(),
            mask: MaskWork::default(),
            repair: RepairWork::default(),
            crop: CropWork::default(),
            line: None,
            dragging: None,
            pressed: false,
            laid_out: (0.0, 0.0),
            under: None,
        }
    }

    pub fn photo(&self) -> &Photo {
        &self.photos[self.at.min(self.photos.len() - 1)]
    }

    pub fn photo_mut(&mut self) -> &mut Photo {
        let at = self.at.min(self.photos.len() - 1);
        &mut self.photos[at]
    }

    pub fn now(&mut self) -> &mut Develop {
        &mut self.photo_mut().now
    }

    pub fn is_raw(&self) -> bool {
        self.goal == Goal::Raw
    }

    /// Goes to another picture of the filmstrip.
    pub fn go(&mut self, to: usize) {
        if to >= self.photos.len() || to == self.at {
            return;
        }
        self.photo_mut().settle();
        self.at = to;
        self.shots = Default::default();
        self.asked = None;
        self.fitted = true;
        self.mask = MaskWork {
            overlay: self.mask.overlay,
            ..MaskWork::default()
        };
        self.repair.chosen = None;
        (self.line, self.dragging, self.pressed) = (None, None, false);
        if let Some(c) = self.photo().now.crop {
            self.crop.wish = Some(c);
        }
    }

    /// The settings as they are drawn: the Crop tool shows all of the
    /// picture, turned.
    pub fn drawn(&self, before: bool) -> Develop {
        let p = self.photo();
        let mut d = if before {
            p.now.before(&p.start)
        } else {
            p.now.clone()
        };
        if self.kit == Kit::Crop && self.is_raw() {
            let size = p.ready().map_or((1, 1), |s| s.size());
            let angle = d.crop.map_or(0.0, |c| c.angle);
            d.crop = Some(Crop {
                edges: super::board::around(size, angle),
                angle,
            });
        }
        d
    }

    /// The size of what is drawn, in full pixels.
    pub fn size(&self) -> (f32, f32) {
        self.warp().map_or((1.0, 1.0), |w| w.to)
    }

    pub fn warp(&self) -> Option<Warp> {
        let source = self.photo().ready()?;
        Some(Warp::new(&self.drawn(false), source.size()))
    }

    pub fn fit(&mut self) {
        let (w, h) = self.size();
        self.view.enlarge = false;
        self.view.fit(w.max(1.0) as u32, h.max(1.0) as u32);
        self.view.center = pos2(w / 2.0, h / 2.0);
        self.fitted = true;
    }
}
