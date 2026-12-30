//! The Mixer Brush: what it is loaded with, and its options.

use egui::{Color32, ColorImage, Popup, PopupCloseBehavior, Sense, TextureOptions, Ui, vec2};
use photogon_core::Rgba8;
use photogon_core::paint::{BrushSettings, Mixer, Mixing, StrokeKit, Wells, can_paint};
use serde::{Deserialize, Serialize};

use super::bar::{Kind, brush, percent, pick, portion};
use super::{Phase, Pointer, Tool, Tools};
use crate::app::PhotogonApp;
use crate::icons::{self, Icon};

/// What the Mixer Brush does besides mixing.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct MixerOptions {
    pub mixing: Mixing,
    /// Fill the reservoir up again after each stroke.
    pub reload: bool,
    /// Wash the canvas's paint out after each stroke.
    pub clean: bool,
    /// Alt-click loads the mean color, not a piece of the picture.
    pub solid_only: bool,
}

impl Default for MixerOptions {
    fn default() -> Self {
        Self {
            mixing: Mixing::default(),
            reload: true,
            clean: true,
            solid_only: false,
        }
    }
}

/// The paint on the brush between strokes, and the foreground color it was
/// loaded with, if it was that.
#[derive(Clone)]
pub struct Loaded {
    pub wells: Wells,
    from: Option<Rgba8>,
}

/// Ready mixtures: wet, load and mix, in percent.
const READY: [(&str, [f32; 3]); 12] = [
    ("Dry", [0.0, 50.0, 0.0]),
    ("Dry, Light Load", [0.0, 5.0, 0.0]),
    ("Dry, Heavy Load", [0.0, 100.0, 0.0]),
    ("Moist", [10.0, 50.0, 50.0]),
    ("Moist, Light Mix", [10.0, 50.0, 10.0]),
    ("Moist, Heavy Mix", [10.0, 50.0, 100.0]),
    ("Wet", [50.0, 50.0, 50.0]),
    ("Wet, Light Mix", [50.0, 50.0, 10.0]),
    ("Wet, Heavy Mix", [50.0, 50.0, 100.0]),
    ("Very Wet", [100.0, 50.0, 50.0]),
    ("Very Wet, Light Mix", [100.0, 50.0, 10.0]),
    ("Very Wet, Heavy Mix", [100.0, 50.0, 100.0]),
];

impl Tools {
    /// The mixture to keep with a brush preset.
    pub fn mixing(&self) -> Option<Mixing> {
        let own = self.options.touch.mixer_brush.mixing;
        (self.current == Tool::MixerBrush).then_some(own)
    }

    /// The paint for the next stroke: what is left on the brush, or the
    /// foreground color where that has changed since.
    fn wells(&self, foreground: Rgba8, size: f32) -> Loaded {
        match &self.wells {
            Some(l) if l.from.is_none_or(|c| c == foreground) => l.clone(),
            _ => Loaded {
                wells: Wells::solid(foreground, size),
                from: Some(foreground),
            },
        }
    }
}

pub fn pointer(app: &mut PhotogonApp, p: Pointer) {
    let o = &app.tools.options.touch;
    let (settings, how) = (o.mixer, o.mixer_brush.clone());
    let at = (p.x, p.y);
    if p.alt && app.tools.mixer.is_none() {
        if p.phase == Phase::Press {
            sample(app, at, settings.size, &how);
        }
        return;
    }
    let (foreground, pen) = (app.foreground, p.held(&settings));
    let Some(tab) = app.tabs.get_mut(app.current) else {
        return;
    };
    if p.phase == Phase::Press {
        if tab.mask_target().is_some() || tab.proof.aids.quick_mask {
            app.notice("The Mixer Brush works on pixels, not on masks.".to_owned());
            return;
        }
        let Some(id) = tab.doc.active.filter(|&id| can_paint(&tab.doc, id)) else {
            app.cannot_paint("Mixer Brush");
            return;
        };
        tab.finish_gesture();
        tab.begin_gesture(Tool::MixerBrush.step());
        app.tools.seed = app.tools.seed.wrapping_add(1);
        let brush = BrushSettings {
            seed: app.tools.seed,
            ..settings
        };
        let loaded = app.tools.wells(foreground, brush.size);
        let kit = StrokeKit {
            images: app.tools.images.clone(),
            pen: Some(pen),
            zoom: tab.view.scale(),
            wear: app.tools.wear,
            ..StrokeKit::default()
        };
        let paint = (how.mixing, loaded.wells.clone());
        app.tools.mixer = Mixer::begin(&mut tab.doc, id, brush, kit, paint, at);
        app.tools.wells = Some(loaded);
        return;
    }
    if let Some(mixer) = &mut app.tools.mixer {
        mixer.line_to(&mut tab.doc, at, pen);
    }
    if p.phase == Phase::Release
        && let Some(mixer) = app.tools.mixer.take()
    {
        let (mut wells, wear) = mixer.finish(&mut tab.doc);
        tab.finish_gesture();
        if how.reload {
            wells.load();
        }
        if how.clean {
            wells.clean();
        }
        app.tools.wear = wear;
        if let Some(l) = &mut app.tools.wells {
            l.wells = wells;
        }
    }
}

/// Alt-click: loads what lies under the brush.
fn sample(app: &mut PhotogonApp, at: (f32, f32), size: f32, how: &MixerOptions) {
    let Some(tab) = app.tab() else {
        return;
    };
    let layer = tab.doc.active.filter(|_| !how.mixing.all_layers);
    let wells = Wells::sample(&tab.doc, layer, at, size);
    if wells.color()[3] == 0 {
        app.status = "There is no paint there to load.".into();
        return;
    }
    let wells = if how.solid_only { wells.mixed() } else { wells };
    app.tools.wells = Some(Loaded { wells, from: None });
    app.status = "The Mixer Brush is loaded from the picture.".into();
}

/// The load as a small picture that opens a menu, and the two buttons.
fn load(app: &mut PhotogonApp, ui: &mut Ui) {
    let size = app.tools.options.touch.mixer.size;
    let loaded = app.tools.wells(app.foreground, size);
    let (side, px) = loaded.wells.look();
    // A few pixels are enough for a swatch.
    const N: usize = 24;
    let small: Vec<Color32> = (0..N * N)
        .map(|i| {
            let at = |v: usize| (side as usize / 6) + v * (side as usize * 2 / 3) / N;
            let [r, g, b, a] = px[at(i / N) * side as usize + at(i % N)];
            Color32::from_rgba_unmultiplied(r, g, b, a)
        })
        .collect();
    let image = ColorImage::new([N, N], small);
    let texture = ui
        .ctx()
        .load_texture("mixer-load", image, TextureOptions::LINEAR);
    let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    ui.painter().rect_filled(rect, 3.0, Color32::from_gray(200));
    egui::Image::new(&texture).paint_at(ui, rect.shrink(1.0));
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Current brush load"));
    let o = &mut app.tools.options.touch.mixer_brush;
    let mut done = None;
    Popup::menu(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            if ui.button("Load Brush").clicked() {
                done = Some(true);
                ui.close();
            }
            if ui.button("Clean Brush").clicked() {
                done = Some(false);
                ui.close();
            }
            ui.separator();
            ui.checkbox(&mut o.solid_only, "Load Solid Colors Only");
        });
    let (mut reload, mut clean) = (o.reload, o.clean);
    let tip = "Load the brush after each stroke";
    if icons::button(ui, Icon::BrushLoad, tip, reload, 24.0).clicked() {
        reload = !reload;
    }
    let tip = "Clean the brush after each stroke";
    if icons::button(ui, Icon::BrushClean, tip, clean, 24.0).clicked() {
        clean = !clean;
    }
    (o.reload, o.clean) = (reload, clean);
    match done {
        // Loading takes the foreground color.
        Some(true) => {
            app.tools.wells = Some(Loaded {
                wells: Wells::solid(app.foreground, size),
                from: Some(app.foreground),
            });
        }
        Some(false) => {
            let mut empty = Wells::solid([0; 4], size);
            empty.clean();
            app.tools.wells = Some(Loaded {
                wells: empty,
                from: None,
            });
        }
        None => {}
    }
}

pub fn bar(app: &mut PhotogonApp, ui: &mut Ui) {
    brush(ui, &mut app.tools.options.touch.mixer, Kind::Mixer);
    load(app, ui);
    let m = &mut app.tools.options.touch.mixer_brush.mixing;
    let now = [m.wet, m.load, m.mix].map(|v| (v * 100.0).round());
    let mut chosen = READY.iter().position(|r| r.1 == now).unwrap_or(READY.len());
    let mut names: Vec<(usize, &str)> = READY.iter().enumerate().map(|(i, r)| (i, r.0)).collect();
    names.push((READY.len(), "Custom"));
    pick(ui, "Mixture", &mut chosen, &names);
    if let Some((_, [wet, load, mix])) = READY.get(chosen).filter(|r| r.1 != now) {
        (m.wet, m.load, m.mix) = (wet / 100.0, load / 100.0, mix / 100.0);
    }
    portion(ui, "Wet", &mut m.wet);
    percent(ui, "Load", &mut m.load);
    ui.add_enabled_ui(m.wet > 0.0, |ui| portion(ui, "Mix", &mut m.mix));
    percent(ui, "Flow", &mut m.flow);
    ui.checkbox(&mut m.all_layers, "Sample All Layers");
    let b = &mut app.tools.options.touch.mixer;
    super::bar_brush::smoothing(ui, b);
}
