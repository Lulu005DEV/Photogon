//! The rows of buttons that stay at the foot of a panel while what is above
//! them scrolls: Layers, Channels, Paths, and an adjustment in Properties.

use egui::{Rect, Ui, UiBuilder, vec2};

use crate::app::PhotogonApp;
use crate::panels::{adjusting, channels, layers, paths};
use crate::workspace::layout::PanelId;

/// Height of a row of buttons, with the space above and below it.
const HEIGHT: f32 = 34.0;

/// The place for the buttons in a panel that fills `rect`, if it has any.
pub(super) fn place(app: &PhotogonApp, id: PanelId, rect: Rect) -> Option<Rect> {
    let has = match id {
        PanelId::Properties => adjusting::has_foot(app),
        PanelId::Layers | PanelId::Channels | PanelId::Paths => app.tab().is_some(),
        _ => false,
    };
    (has && rect.height() > HEIGHT + 20.0).then(|| rect.with_min_y(rect.bottom() - HEIGHT))
}

/// Moves what comes next to the right end of the row, where `count` buttons
/// `side` points wide go.
pub fn to_the_right(ui: &mut Ui, count: usize, side: f32) {
    const GAP: f32 = 5.0;
    ui.spacing_mut().item_spacing.x = GAP;
    let all = count as f32 * (side + GAP) - GAP;
    ui.add_space((ui.available_width() - all - GAP).max(0.0));
}

pub(super) fn show(app: &mut PhotogonApp, ui: &mut Ui, id: PanelId, foot: Rect, live: bool) {
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().hline(foot.x_range(), foot.top(), stroke);
    let builder = UiBuilder::new()
        .id_salt(("panel-foot", id))
        .max_rect(foot.shrink2(vec2(0.0, 4.0)));
    let mut ui = ui.new_child(builder);
    ui.shrink_clip_rect(foot);
    ui.add_enabled_ui(live, |ui| match id {
        PanelId::Layers => layers::footer(app, ui),
        PanelId::Channels => channels::footer(app, ui),
        PanelId::Paths => paths::footer(app, ui),
        _ => adjusting::foot(app, ui),
    });
}
