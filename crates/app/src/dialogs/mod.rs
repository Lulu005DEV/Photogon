//! Modal dialogs.

mod about;
mod amount;
mod apply_image;
mod automate;
mod batch;
mod calculations;
mod camera_panel;
mod channel;
mod create_shape;
mod customize_menus;
mod defringe;
mod delete_layers;
mod displace;
mod duotone;
mod duplicate_image;
mod duplicate_layer;
mod edit_toolbar;
mod effect;
mod effect_preview;
mod export;
mod fade;
mod file_info;
mod file_list;
mod fill;
mod filter_blend;
mod filter_pane;
mod find_text;
mod focus;
mod frame;
mod gallery;
mod gallery_tiles;
mod guide_layout;
mod image_ops;
mod import;
mod kinds;
mod merge_first;
mod message;
mod mode;
mod naming;
mod need_pixels;
mod new_doc;
mod new_guide;
mod new_layer;
mod open_as;
mod operand;
pub mod palette;
mod palette_entry;
mod panel_options;
mod path_dialogs;
mod picture_pane;
mod preferences;
pub(crate) mod presets;
pub(crate) mod preview;
mod profile;
mod quick_mask;
mod range;
mod recover;
mod render_job;
mod save_options;
mod save_tool_preset;
mod save_workspace;
mod script;
mod selection;
mod shortcut_list;
mod shortcuts;
mod size;
mod sky;
mod spelling;
mod stack;
mod stroke;
mod style;
mod tidy;
mod tidying;
mod to_files;
mod tool_keys;
mod transform_sel;
mod trap;
mod upscale;
mod variables;
mod warp_text;
mod web;
mod workbench;

pub use amount::{AmountDialog, AmountKind};
pub use apply_image::ApplyDialog;
pub use automate::{FitDialog, HdrFiles, MergeDialog, SheetDialog, SlidesDialog};
pub use batch::{BatchDialog, Mode as BatchMode};
pub use calculations::CalcDialog;
pub use channel::{ChannelDialog, ChannelSource, CopyChannel};
pub use create_shape::CreateShape;
pub use customize_menus::CustomizeMenus;
pub use displace::DisplaceDialog;
pub use duplicate_image::{DuplicateImage, stem};
pub use duplicate_layer::DuplicateDialog;
pub use edit_toolbar::EditToolbar;
pub use effect::{Effect, EffectDialog};
pub use export::{ExportSettings, SizeMode, SizeRow};
pub use fade::FadeDialog;
pub use file_info::FileInfo;
pub use fill::{Contents as FillContents, FillDialog, from_history as fill_from_history};
pub use filter_blend::FilterBlend;
pub use filter_pane::FilterPane;
pub use find_text::FindDialog;
pub use focus::FocusDialog;
pub use frame::{
    Outcome, beside, beside_canvas, choice, dialog_rect, frame, frame_sized, given_up, last_line,
    modal, note_rect,
};
pub use gallery::{Choices, Gallery};
pub use guide_layout::GuideLayout;
pub use image_ops::{RotateDialog, TrimDialog};
pub use import::ImportDialog;
pub use kinds::Dialog;
pub use merge_first::{MergeFirst, merge_all};
pub use mode::ModeDialog;
pub use naming::{NameDialog, NameFor};
pub use new_doc::{Fill as NewFill, NewDocument, NewMode, SavedSize};
pub use new_guide::NewGuideDialog;
pub use new_layer::{Makes, NewLayer};
pub use open_as::OpenAs;
pub use palette::Palette;
pub use panel_options::PanelOptions;
pub use path_dialogs::PathDialog;
pub use picture_pane::PicturePane;
pub use preferences::{Page as PrefsPage, Preferences};
pub use profile::{Kind as ProfileKind, ProfileDialog};
pub use range::RangeDialog;
pub use save_options::SaveOptions;
pub use save_tool_preset::SaveToolPreset;
pub use save_workspace::SaveWorkspace;
pub use script::ScriptDialog;
pub use selection::SelectionDialog;
pub use shortcut_list::ShortcutList;
pub use size::{Extension, SizeDialog};
pub use sky::SkyDialog;
pub use spelling::SpellDialog;
pub use stack::{AlignDialog, BlendDialog, StackDialog};
pub use stroke::StrokeDialog;
pub use style::{Kind as EffectKind, Page as StylePage, StyleDialog};
pub(crate) use style::{pattern as style_pattern, widgets as style_widgets};
pub use tidy::Tidy;
pub use tidying::TidyingDialog;
pub use to_files::ToFiles;
pub use tool_keys::ToolKeys;
pub use transform_sel::TransformSelDialog;
pub use trap::TrapDialog;
pub use upscale::UpscaleDialog;
pub use variables::VariablesDialog;
pub use warp_text::WarpDialog;
pub use web::{Look as WebLook, WebDialog};

use egui::Context;

use crate::app::PhotogonApp;

pub fn show(app: &mut PhotogonApp, ctx: &Context) {
    let Some(mut dialog) = app.dialog.take() else {
        return;
    };
    let outcome = match &mut dialog {
        Dialog::New(settings) => new_doc::show(app, ctx, settings),
        Dialog::Export(settings) => export::show(app, ctx, settings),
        Dialog::Stack(dialog) => stack::load(app, ctx, dialog),
        Dialog::Align(dialog) => stack::align(app, ctx, dialog),
        Dialog::Blend(dialog) => stack::blend(app, ctx, dialog),
        Dialog::Web(dialog) => web::show(app, ctx, dialog),
        Dialog::ToFiles(dialog) => to_files::show(app, ctx, dialog),
        Dialog::Import(dialog) => import::show(app, ctx, dialog),
        Dialog::Message { title, lines } => message::show(ctx, title, lines),
        Dialog::ConfirmClose { tab } => message::confirm_close(app, ctx, *tab),
        Dialog::SaveOptions(dialog) => save_options::show(app, ctx, dialog),
        Dialog::Amount(amount) => amount::show(app, ctx, amount),
        Dialog::Size(dialog) => size::show(app, ctx, dialog),
        Dialog::Effect(dialog) => effect::show(app, ctx, dialog),
        Dialog::Palette(state) => palette::show(app, ctx, state),
        Dialog::NewLayer(state) => new_layer::show(app, ctx, state),
        Dialog::Duplicate(state) => duplicate_layer::show(app, ctx, state),
        Dialog::DuplicateImage(state) => duplicate_image::show(app, ctx, state),
        Dialog::DeleteLayers { ask_again } => delete_layers::show(app, ctx, ask_again),
        Dialog::Defringe { width } => defringe::show(app, ctx, width),
        Dialog::Tidying(state) => tidying::show(app, ctx, state),
        Dialog::Fill(state) => fill::show(app, ctx, state),
        Dialog::Fade(state) => fade::show(app, ctx, state),
        Dialog::Stroke(state) => stroke::show(app, ctx, state),
        Dialog::Preferences(prefs) => preferences::show(app, ctx, prefs),
        Dialog::QuickMask(look) => quick_mask::show(app, ctx, look),
        Dialog::Profile(dialog) => profile::show(app, ctx, dialog),
        Dialog::ColorSettings(dialog) => crate::color_settings::show(app, ctx, dialog),
        Dialog::Trap(d) => trap::show(app, ctx, d),
        Dialog::Proof(d) => crate::color_settings::show_proof(app, ctx, d),
        Dialog::PasteQuestion(d) => crate::color_settings::show_paste(app, ctx, d),
        Dialog::ProfileQuestion(d) => crate::color_settings::show_question(app, ctx, d),
        Dialog::Mode(dialog) => mode::show(app, ctx, dialog),
        Dialog::MergeFirst(dialog) => merge_first::show(app, ctx, dialog),
        Dialog::CopyChannel(state) => channel::show_copy(app, ctx, state),
        Dialog::Channel(dialog) => channel::show(app, ctx, dialog),
        Dialog::Selection(dialog) => selection::show(app, ctx, dialog),
        Dialog::Apply(dialog) => apply_image::show(app, ctx, dialog),
        Dialog::Calc(dialog) => calculations::show(app, ctx, dialog),
        Dialog::Recover(found) => recover::show_recovered(app, ctx, found),
        Dialog::Range(dialog) => range::show(app, ctx, dialog),
        Dialog::Focus(dialog) => focus::show(app, ctx, dialog),
        Dialog::TransformSel(dialog) => transform_sel::show(app, ctx, dialog),
        Dialog::Style(dialog) => style::show(app, ctx, dialog),
        Dialog::Upscale(dialog) => upscale::show(app, ctx, dialog),
        Dialog::Sky(dialog) => sky::show(app, ctx, dialog),
        Dialog::Find(dialog) => find_text::show(app, ctx, dialog),
        Dialog::Spell(dialog) => spelling::show(app, ctx, dialog),
        Dialog::Rotate(dialog) => image_ops::rotate(app, ctx, dialog),
        Dialog::OpenAs(dialog) => open_as::show(app, ctx, dialog),
        Dialog::FileInfo(dialog) => file_info::show(app, ctx, dialog),
        Dialog::Trim(dialog) => image_ops::trim(app, ctx, dialog),
        Dialog::NewGuide(dialog) => new_guide::show(app, ctx, dialog),
        Dialog::GuideLayout(layout) => guide_layout::show(app, ctx, layout),
        Dialog::SaveWorkspace(dialog) => save_workspace::show(app, ctx, dialog),
        Dialog::EditToolbar(dialog) => edit_toolbar::show(app, ctx, dialog),
        Dialog::ShortcutList(dialog) => shortcut_list::show(app, ctx, dialog),
        Dialog::About => about::show(app, ctx),
        Dialog::Report(dialog) => crate::report::show(app, ctx, dialog),
        Dialog::SaveToolPreset(dialog) => save_tool_preset::show(app, ctx, dialog),
        Dialog::CustomizeMenus(dialog) => customize_menus::show(app, ctx, dialog),
        Dialog::ToolKeys(dialog) => tool_keys::show(app, ctx, dialog),
        Dialog::Batch(dialog) => batch::show(app, ctx, dialog),
        Dialog::Script(dialog) => script::show(app, ctx, dialog),
        Dialog::Variables(dialog) => variables::show(app, ctx, dialog),
        Dialog::NeedPixels(need) => need_pixels::show(app, ctx, *need),
        Dialog::Path(dialog) => path_dialogs::show(app, ctx, dialog),
        Dialog::CreateShape(dialog) => create_shape::show(app, ctx, dialog),
        Dialog::Name(dialog) => naming::show(app, ctx, dialog),
        Dialog::PanelOptions(which) => panel_options::show(app, ctx, which),
        Dialog::Warp(dialog) => warp_text::show(app, ctx, dialog),
        Dialog::FilterBlend(dialog) => filter_blend::show(app, ctx, dialog),
        Dialog::Tidy(dialog) => tidy::show(app, ctx, dialog),
        Dialog::Displace(dialog) => displace::show(app, ctx, dialog),
        Dialog::Fit(dialog) => automate::fit(app, ctx, dialog),
        Dialog::Photomerge(dialog) => automate::photomerge(app, ctx, dialog),
        Dialog::Hdr(dialog) => automate::hdr(app, ctx, dialog),
        Dialog::Sheet(dialog) => automate::sheet(app, ctx, dialog),
        Dialog::Slides(dialog) => automate::slides(app, ctx, dialog),
        Dialog::Model(offer) => crate::models::offer::show(app, ctx, offer),
    };
    // A dialog may have opened a follow-up; do not overwrite it.
    if outcome == Outcome::Keep && app.dialog.is_none() {
        app.dialog = Some(dialog);
    }
    app.ask_the_next_question();
}
