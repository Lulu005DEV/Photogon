//! The Timeline panel (basic): frames made of layer states. A frame keeps
//! which layers are shown, how opaque they are and where they sit; the panel
//! shows them as a strip of small pictures, and plays them as a preview.

pub mod controls;
mod play;
mod strip;
mod thumbs;

use egui::{Align2, Color32, FontId, Rect, Sense, Ui, Vec2, pos2, vec2};

use crate::app::PhotogonApp;
pub use play::Play;

pub struct State {
    /// The frame the controls act on.
    pub selected: usize,
    pub play: Option<Play>,
    thumbs: thumbs::Thumbs,
    /// A frame time being typed or dragged, until it is let go.
    time: Option<u32>,
    /// How many frames Tween adds.
    tween: usize,
    /// Bring the selected frame into view in the strip.
    scroll_to: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            selected: 0,
            play: None,
            thumbs: thumbs::Thumbs::default(),
            time: None,
            tween: 3,
            scroll_to: false,
        }
    }
}

/// The preview is drawn no larger than this, in points.
const PREVIEW: Vec2 = Vec2::new(240.0, 130.0);

pub fn show(app: &mut PhotogonApp, ui: &mut Ui) {
    let Some(tab) = app.tabs.get_mut(app.current) else {
        ui.weak("No document");
        return;
    };
    let state = &mut app.workspace.timeline;
    state.thumbs.begin(tab.id, &tab.doc);
    let count = tab.doc.extras.timeline.frames.len();
    state.selected = state.selected.min(count.saturating_sub(1));
    ui.weak(
        "Basic: a frame is a saved state of the layers (shown, opacity, position). \
         Change the layers, then press Update Frame to keep the change in the frame \
         that is selected.",
    );
    if count == 0 {
        state.play = None;
        controls::empty(ui, tab, state);
        return;
    }
    preview(ui, tab, state);
    strip::show(ui, tab, state);
    controls::show(ui, tab, state);
}

/// The frame on show, larger than in the strip: the one that is playing, or
/// else the selected one. The space is always kept, so the buttons below do
/// not move when playing starts.
fn preview(ui: &mut Ui, tab: &mut crate::session::Tab, state: &mut State) {
    let now = ui.ctx().input(|i| i.time);
    if let Some(play) = &mut state.play {
        if play.advance(&tab.doc.extras.timeline, now) {
            let wait = (play.next_at - now).max(0.0);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(wait));
        } else {
            state.play = None;
        }
    }
    let at = state.play.as_ref().map_or(state.selected, |p| p.at);
    let max = (PREVIEW.x as u32, PREVIEW.y as u32);
    let hs = tab.history.state();
    let texture = state.thumbs.get(ui.ctx(), &tab.doc, hs, at, max);
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), PREVIEW.y), Sense::hover());
    match texture {
        Some(t) => {
            let size = t.resolution_vec2().min(PREVIEW);
            let at = Rect::from_center_size(area.center(), size);
            ui.painter().image(
                t.id(),
                at,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        None => {
            ui.painter().text(
                area.center(),
                Align2::CENTER_CENTER,
                "Drawing frame…",
                FontId::proportional(12.0),
                crate::theme::text_dim(),
            );
        }
    }
    let caption = if state.play.is_some() {
        format!("Playing frame {}", at + 1)
    } else {
        format!("Frame {}", at + 1)
    };
    ui.vertical_centered(|ui| ui.weak(caption));
}
