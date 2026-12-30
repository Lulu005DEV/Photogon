//! Pixel edits on a layer that is not made of pixels (text, shapes, fills,
//! smart objects): a dialog offers to rasterize it, or for filters to make
//! it a smart object, and then goes on with what was asked for.

use egui::Context;
use photogon_core::filter::fx::FxKind;
use photogon_core::{LayerId, LayerKind};

use super::{Command, effects, effects_more};
use crate::app::PhotogonApp;
use crate::dialogs::Dialog;
use crate::tools::Tool;

/// What was asked for, and is done once the layer has pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Then {
    Command(Command),
    Fx(FxKind),
    /// A tool was used on the picture; it can be used again afterwards.
    Tool(Tool),
}

/// The question in the dialog.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeedPixels {
    pub layer: LayerId,
    pub then: Then,
    /// A smart object would do too: filters stay editable on one.
    pub smart: bool,
}

/// Commands that change the pixels of the active layer.
fn edits_pixels(command: Command) -> bool {
    use Command as C;
    matches!(
        command,
        effect_commands!()
            | C::Invert
            | C::LastFilter
            | C::FillDialog
            | C::ContentAwareFill
            | C::StrokeDialog
    ) || matches!(
        command,
        C::Clear | C::Cut | C::ApplyImage | C::SkyReplacement
    )
}

/// The active layer, if it is on show, may be changed and holds a
/// description instead of pixels. Not while its mask is being edited.
fn described(app: &PhotogonApp) -> Option<(LayerId, bool)> {
    let tab = app.tab()?;
    if app.jobs.is_busy() || tab.proof.aids.quick_mask || tab.mask_target().is_some() {
        return None;
    }
    let l = tab.doc.active_layer()?;
    let open = l.props.visible && !l.props.locks.pixels;
    let smart = matches!(l.props.kind, LayerKind::Smart(_));
    let made = matches!(
        l.props.kind,
        LayerKind::Text(_) | LayerKind::Shape(_) | LayerKind::Fill(_)
    );
    (open && (made || smart)).then_some((l.id, smart))
}

/// The layer `command` would have to ask about before it can run.
fn asks(app: &PhotogonApp, command: Command) -> Option<NeedPixels> {
    let (layer, is_smart) =
        described(app).filter(|_| edits_pixels(command) && effects_more::possible(app, command))?;
    let selected = app.tab()?.doc.selection.is_some();
    let on_selection = matches!(
        command,
        Command::Clear | Command::Cut | Command::StrokeDialog | Command::ContentAwareFill
    );
    if on_selection && !selected || command == Command::LastFilter && app.last_filter.is_none() {
        return None;
    }
    // A smart object takes filters as they are.
    if is_smart && effects::smart_target(app, command) {
        return None;
    }
    let start = effects::effect_of(command, app.foreground, app.background);
    let filter = matches!(start, Some(crate::dialogs::Effect::Filter(_)));
    Some(NeedPixels {
        layer,
        then: Then::Command(command),
        smart: !is_smart
            && (filter
                || matches!(
                    command,
                    Command::FilterGallery | Command::CameraRawFilter | Command::Liquify
                )),
    })
}

/// Whether `command` can be offered because the dialog leads to it.
pub fn offers(app: &PhotogonApp, command: Command) -> bool {
    asks(app, command).is_some()
}

/// The same for the filters of the table.
pub fn offers_fx(app: &PhotogonApp) -> bool {
    described(app).is_some_and(|(_, smart)| !smart)
}

/// Opens the dialog if `command` needs it. True when it did.
pub fn ask(app: &mut PhotogonApp, command: Command) -> bool {
    let need = asks(app, command);
    open(app, need)
}

pub fn ask_fx(app: &mut PhotogonApp, kind: FxKind) -> bool {
    let need = described(app)
        .filter(|s| !s.1)
        .map(|(layer, _)| NeedPixels {
            layer,
            then: Then::Fx(kind),
            smart: true,
        });
    open(app, need)
}

fn open(app: &mut PhotogonApp, need: Option<NeedPixels>) -> bool {
    if let Some(need) = need {
        app.dialog = Some(Dialog::NeedPixels(need));
    }
    need.is_some()
}

/// Tools that paint on or retouch the active layer.
fn paints(app: &PhotogonApp, tool: Tool) -> bool {
    use Tool as T;
    match tool {
        T::Brush | T::Pencil | T::Eraser | T::PatternStamp | T::BackgroundEraser => true,
        T::ColorReplace | T::MagicEraser | T::HistoryBrush | T::ArtHistoryBrush => true,
        T::Blur | T::Sharpen | T::Smudge | T::Dodge | T::Burn | T::Sponge | T::MixerBrush => true,
        T::Stamp | T::Heal | T::SpotHeal | T::Remove | T::Patch | T::ContentMove => true,
        T::RedEye | T::Fill => true,
        T::Gradient => app.tools.options.gradient_classic && app.gradient.is_none(),
        _ => false,
    }
}

/// Opens the dialog when `tool` is pressed on a layer it cannot paint on.
pub fn ask_tool(app: &mut PhotogonApp, tool: Tool) -> bool {
    if !paints(app, tool) {
        return false;
    }
    let need = described(app).map(|(layer, _)| NeedPixels {
        layer,
        then: Then::Tool(tool),
        smart: false,
    });
    open(app, need)
}

/// Rasterizes or converts the layer, then goes on.
pub fn go_on(app: &mut PhotogonApp, ctx: &Context, need: NeedPixels, smart: bool) {
    let id = need.layer;
    let Some(tab) = app.tab_mut() else {
        return;
    };
    let done = if smart {
        tab.edit("Convert to Smart Object", |doc| doc.convert_to_smart(id))
    } else {
        tab.edit("Rasterize Layer", |doc| doc.rasterize(id))
    };
    if !done {
        app.notice("This layer is empty, so there is nothing to change.");
        return;
    }
    match need.then {
        Then::Command(c) => app.run(ctx, c),
        Then::Fx(kind) => app.run_fx(ctx, kind),
        Then::Tool(_) => {}
    }
}
