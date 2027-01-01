//! Application state.

use egui::Context;
use photogon_core::Rgba8;
use photogon_core::color::{BLACK, WHITE};

use crate::canvas::checker::Checker;
use crate::canvas::renderer::Renderer;
use crate::dialogs::Dialog;
use crate::files::{FilePicker, FileRequest, NativePicker};
use crate::fonts::Fonts;
use crate::jobs::Jobs;
use crate::panels::layers::{LayerPanel, Thumbnails};
use crate::preview::Preview;
use crate::session::Tab;
use crate::settings::{Config, Keymap, Settings};
use crate::tools::Tools;
use crate::transforming::Session;

pub struct PhotogonApp {
    pub tabs: Vec<Tab>,
    pub current: usize,
    pub tools: Tools,
    /// Saved brushes, read from the settings folder.
    pub brushes: crate::brushes::BrushLibrary,
    /// Saved gradients, read from the settings folder.
    pub gradients: crate::gradients::GradientLibrary,
    /// Saved patterns, read from the settings folder.
    pub patterns: crate::patterns::PatternLibrary,
    /// Sending tiles to the scratch disk.
    pub resting: crate::memory::Resting,
    /// The foreground color the recent colors know of.
    pub(crate) last_foreground: Option<photogon_core::Rgba8>,
    /// Colour swatches, read from the settings folder.
    pub swatches: crate::swatches::SwatchLibrary,
    /// Saved character and paragraph styles.
    pub type_styles: crate::text_styles::TextStyleLibrary,
    /// Custom shapes for the Shape tool.
    pub shapes: crate::shape_library::ShapeLibrary,
    /// The colour of the desktop pixel under the Eyedropper while it is
    /// dragged out of the picture.
    pub screen_colour: Option<photogon_core::Rgba8>,
    /// Reads a desktop pixel. Tests swap in their own.
    pub screen_sampler: fn(i32, i32) -> Option<photogon_core::Rgba8>,
    /// Reads a picture from the system clipboard. Tests swap in their own.
    pub clipboard_reader: fn() -> Option<egui::ColorImage>,
    /// A gradient waiting on the canvas to be edited or applied.
    pub gradient: Option<crate::tools::gradient::Session>,
    pub foreground: Rgba8,
    pub background: Rgba8,
    pub dialog: Option<Dialog>,
    /// The fill layer the Color Picker is open for.
    pub picking_fill: Option<photogon_core::LayerId>,
    pub jobs: Jobs,
    pub renderer: Renderer,
    pub checker: Checker,
    /// File dialogs to open at the end of the frame.
    pub requests: Vec<FileRequest>,
    /// SVG and PDF files waiting for their Open dialog.
    pub import_queue: Vec<crate::dialogs::ImportDialog>,
    /// The answer of Ask When Pasting, for the paste that waited for it.
    pub paste_numbers: Option<bool>,
    /// Opened pictures whose color profile is to be asked about.
    pub profile_queue: Vec<(u64, crate::color_settings::Asked)>,
    pub clipboard: Option<photogon_core::select::pixels::Clip>,
    /// Whole layers copied with Copy Layers, ready to paste into any document.
    pub layer_clip: Option<photogon_core::doc::LayerClip>,
    /// A layer style copied with Copy Layer Style.
    pub style_clip: Option<photogon_core::doc::LayerEffects>,
    pub picker: Box<dyn FilePicker>,
    pub(crate) pen: crate::pen::PenLink,
    /// Files opened and Quit chosen outside the window, on a Mac.
    pub arrivals: Option<crate::arrivals::Source>,
    pub status: String,
    /// What a test report will tell.
    pub report: crate::report::Watch,
    /// Commands that came while something was being worked out, and the
    /// picture they were for.
    pub(crate) later: Vec<(Option<u64>, Vec<crate::commands::Command>)>,
    /// The message over the canvas.
    pub notice: crate::canvas::notice::Notice,
    pub layer_panel: LayerPanel,
    pub thumbnails: Thumbnails,
    pub fonts: Fonts,
    /// The spelling dictionary, loaded the first time it is needed.
    pub speller: Option<photogon_core::text::spell::Speller>,
    /// A live preview in progress; the document is not committed meanwhile.
    pub preview: Option<Preview>,
    pub(crate) preview_count: u64,
    pub transform: Option<Session>,
    /// Select and Mask, while it has the window.
    pub refining: Option<Box<crate::refining::Session>>,
    /// The Camera Raw window.
    pub develop: Option<Box<crate::develop::Session>>,
    /// Liquify and the other windows that fill the program.
    pub stage: Option<crate::stage::Stage>,
    /// The window was asked to close and is waiting on unsaved work.
    pub quitting: bool,
    /// For "repeat last filter".
    pub last_filter: Option<(&'static str, photogon_core::doc::SmartWork)>,
    /// Where settings and recovery copies are kept; `None` saves nothing.
    pub config: Option<Config>,
    pub settings: Settings,
    /// Trained models the person downloaded.
    pub models: crate::models::Models,
    /// Whether there is a new version, and how far it is.
    pub updates: crate::updates::Updates,
    pub keymap: Keymap,
    pub(crate) saved_settings: String,
    /// Names this run's recovery files.
    pub(crate) session: String,
    pub(crate) last_autosave: f64,
    pub(crate) last_sync: f64,
    /// Tabs waiting to be closed by Close Others or Close All.
    pub closing: Vec<u64>,
    /// Interface state that belongs to no document (0.2 Phase 9).
    pub workspace: crate::workspace::Workspace,
    pub(crate) next_tab: u64,
    /// The number in the name of the next new picture.
    pub(crate) next_untitled: u32,
    /// How many files were asked for so far, to keep their tabs in that order.
    pub(crate) asked: u64,
}

impl PhotogonApp {
    /// Something has taken the place of the documents: Camera Raw, Select and
    /// Mask, Liquify and so on.
    pub fn is_in_a_window(&self) -> bool {
        self.refining.is_some() || self.develop.is_some() || self.stage.is_some()
    }

    /// Loads the dictionary on first use; false when it cannot be loaded.
    pub fn speller(&mut self) -> Option<()> {
        if self.speller.is_none() {
            self.speller = photogon_core::text::spell::Speller::english();
        }
        self.speller.as_ref().map(|_| ())
    }

    pub fn new(ctx: &Context) -> Self {
        Self::with_config(ctx, Config::from_environment())
    }

    /// `None` keeps the settings in memory and saves nothing (tests do this).
    pub fn with_config(ctx: &Context, config: Option<Config>) -> Self {
        crate::theme::apply(ctx);
        let mut app = Self::blank(ctx);
        app.load_settings(ctx, config);
        app.offer_recovery();
        app
    }

    fn blank(ctx: &Context) -> Self {
        Self {
            tabs: Vec::new(),
            current: 0,
            tools: Tools::default(),
            brushes: crate::brushes::BrushLibrary::default(),
            gradients: crate::gradients::GradientLibrary::default(),
            patterns: crate::patterns::PatternLibrary::default(),
            resting: Default::default(),
            last_foreground: None,
            swatches: crate::swatches::SwatchLibrary::default(),
            type_styles: crate::text_styles::TextStyleLibrary::default(),
            shapes: crate::shape_library::ShapeLibrary::load(None).0,
            screen_colour: None,
            screen_sampler: crate::screen::colour_at,
            clipboard_reader: crate::commands::system_image,
            gradient: None,
            foreground: BLACK,
            background: WHITE,
            dialog: None,
            picking_fill: None,
            jobs: Jobs::default(),
            renderer: Renderer::new(ctx),
            checker: Checker::new(ctx, &Default::default()),
            requests: Vec::new(),
            import_queue: Vec::new(),
            paste_numbers: None,
            profile_queue: Vec::new(),
            picker: Box::new(NativePicker),
            pen: crate::pen::PenLink::default(),
            arrivals: None,
            clipboard: None,
            layer_clip: None,
            style_clip: None,
            status: String::new(),
            report: crate::report::Watch::default(),
            later: Vec::new(),
            notice: Default::default(),
            layer_panel: LayerPanel::default(),
            thumbnails: Thumbnails::default(),
            fonts: Fonts::load(),
            speller: None,
            preview: None,
            preview_count: 0,
            transform: None,
            refining: None,
            develop: None,
            stage: None,
            quitting: false,
            last_filter: None,
            config: None,
            settings: Settings::default(),
            models: Default::default(),
            updates: Default::default(),
            keymap: Keymap::default(),
            saved_settings: String::new(),
            session: crate::recovery::new_session(),
            last_autosave: 0.0,
            last_sync: 0.0,
            closing: Vec::new(),
            workspace: Default::default(),
            next_tab: 1,
            next_untitled: 1,
            asked: 0,
        }
    }

    pub fn tab(&self) -> Option<&Tab> {
        self.tabs.get(self.current)
    }

    pub fn tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.current)
    }

    /// True while jobs or compositing are still in progress.
    pub fn is_busy(&self) -> bool {
        let gliding = self.tab().is_some_and(|t| t.view.glide.is_some());
        self.jobs.is_busy() || self.renderer.is_busy() || gliding
    }
}
