//! New fill layers: a colour, a gradient or a pattern across the canvas.

use egui::{Context, Id};
use photogon_core::doc::{MaskStart, add_mask};
use photogon_core::fill::{ColorRamp, Fill, GradientFill, PatternFill};
use photogon_core::select;
use photogon_core::{Layer, LayerId, LayerKind, Rgba8};

use super::Command;
use crate::app::PhotogonApp;
use crate::color_picker as picker;
use crate::workspace::layout::PanelId;

fn owner(id: LayerId) -> Id {
    Id::unique(("photogon-fill-layer", id.0))
}

impl PhotogonApp {
    /// Adds a fill layer above the active one, masked by the selection. A
    /// solid color asks for the color; the others open in Properties.
    pub(super) fn new_fill_layer(&mut self, ctx: &Context, command: Command) {
        let (fg, bg) = (self.foreground, self.background);
        let Some(tab) = self.tab_mut() else {
            return;
        };
        let (fill, title) = match command {
            Command::NewFillSolid => (Fill::Solid(fg), "Color Fill"),
            Command::NewFillGradient => {
                let fill = GradientFill {
                    ramp: ColorRamp::two(fg, bg),
                    ..GradientFill::default()
                };
                (Fill::Gradient(fill), "Gradient Fill")
            }
            _ => (Fill::Pattern(PatternFill::default()), "Pattern Fill"),
        };
        tab.finish_gesture();
        tab.begin_gesture(&format!("New {title} Layer"));
        let doc = &mut tab.doc;
        let name = doc.unique_name(title);
        let layer = Layer::new(doc.allocate_id(), name, LayerKind::Fill(Box::new(fill)));
        let id = doc.insert_above_active(layer);
        if add_mask(doc, id, MaskStart::RevealSelection) {
            select::deselect(doc);
        } else {
            add_mask(doc, id, MaskStart::RevealAll);
        }
        tab.mask_of = None;
        if command == Command::NewFillSolid {
            picker::open_for_new(ctx, owner(id), "Solid Color", fg);
            self.picking_fill = Some(id);
        } else {
            tab.finish_gesture();
            self.open_panel(PanelId::Properties);
        }
    }

    /// The Color Picker for a color fill layer. False if it is not one.
    pub fn pick_fill_color(&mut self, ctx: &Context, id: LayerId) -> bool {
        let Some(color) = self.fill_color(id) else {
            return false;
        };
        picker::open(ctx, owner(id), "Solid Color", color, false);
        self.picking_fill = Some(id);
        true
    }

    fn fill_color(&self, id: LayerId) -> Option<Rgba8> {
        match &self.tab()?.doc.layer(id)?.props.kind {
            LayerKind::Fill(fill) => match fill.as_ref() {
                Fill::Solid(c) => Some(*c),
                _ => None,
            },
            _ => None,
        }
    }

    /// Hands the picker's color to the fill layer it was opened for.
    pub(crate) fn follow_fill_color(&mut self, ctx: &Context) {
        let Some(id) = self.picking_fill else {
            return;
        };
        if !picker::is_open(ctx) {
            self.picking_fill = None;
            return;
        }
        let Some(mut color) = self.fill_color(id) else {
            return;
        };
        if picker::deliver(ctx, owner(id), &mut color)
            && let Some(tab) = self.tab_mut()
        {
            tab.begin_gesture("Modify Color Fill Layer");
            if let Some(l) = tab.doc.layer_mut(id) {
                l.props.kind = LayerKind::Fill(Box::new(Fill::Solid(color)));
            }
        }
    }
}
