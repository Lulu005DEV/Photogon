//! What each command does.

use egui::{Context, ViewportCommand};

use super::Command;
use crate::app::PhotogonApp;
use crate::canvas::view::View;
use crate::dialogs::{Dialog, ExportSettings, FillDialog, NewDocument, StrokeDialog};
use crate::files::FileRequest;

impl PhotogonApp {
    pub fn run(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        if !command.enabled(self) {
            return self.keep_for_later(vec![command]);
        }
        if !self.leave_channel_for(command) {
            return;
        }
        // Undo drops a gradient that was never applied; anything else
        // applies it first.
        if command == C::Undo && self.gradient.is_some() {
            return crate::tools::gradient::cancel(self);
        }
        crate::tools::finish_text(self);
        crate::tools::gradient::commit(self);
        if super::pixels_first::ask(self, command) {
            return;
        }
        match command {
            C::New => {
                self.dialog = Some(Dialog::New(Box::new(NewDocument::for_app(self))));
            }
            C::Open => self.requests.push(FileRequest::Open),
            C::Save => self.request_save(false),
            C::SaveAs => self.request_save(true),
            C::Export => self.dialog = Some(Dialog::Export(ExportSettings::default())),
            C::FileInfo => self.run_file_info(),
            C::Print => self.say_how_to_print(),
            C::CloseTab => self.request_close(self.current),
            C::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            C::Paste | C::PasteInPlace | C::PasteInto | C::PasteOutside => self.run_paste(command),
            C::CopyMerged => self.copy_merged(ctx),
            C::LayerFromBackground | C::BackgroundFromLayer => self.run_background(command),
            C::Cut
            | C::Copy
            | C::Clear
            | C::FillForeground
            | C::FillBackground
            | C::FillForegroundKeep
            | C::FillBackgroundKeep
            | C::CropToSelection => self.run_edit_command(ctx, command),
            C::ContentAwareFill => crate::stage::refill::begin(self),
            C::FillDialog => self.dialog = Some(Dialog::Fill(FillDialog::default())),
            C::Fade | C::ToggleLastState => self.run_fade(command),
            C::TransformAgain | C::TransformAgainCopy => {
                crate::transforming::again(self, command == C::TransformAgainCopy);
            }
            C::StrokeDialog => {
                self.dialog = Some(Dialog::Stroke(StrokeDialog::new(self.foreground)));
            }
            C::SelectAll
            | C::Deselect
            | C::InvertSelection
            | C::SelectOpaque
            | C::Feather
            | C::Expand
            | C::Contract => self.run_select_command(command),
            select_more_commands!() => self.run_select_more(ctx, command),
            type_commands!() => self.run_type_command(command),
            shape_commands!() => self.run_shape_command(command),
            transform_commands!() => self.run_transform_command(ctx, command),
            panel_commands!() => self.run_panel_command(command),
            guide_commands!() => self.run_guide_command(command),
            interface_commands!() => self.run_interface_command(ctx, command),
            automate_commands!() => self.run_automate_command(ctx, command),
            mask_more_commands!() => self.run_mask_more(command),
            file_more_commands!() => self.run_file_more(ctx, command),
            smart_commands!() => self.run_smart(command),
            new_adjustment_commands!() => {
                self.new_adjustment_layer(command);
                self.open_panel(crate::workspace::layout::PanelId::Properties);
            }
            vector_mask_commands!() => self.run_vector_mask(command),
            layer_more_commands!() => self.run_layer_more(ctx, command),
            tidying_commands!() => self.run_tidying(ctx, command),
            channel_load_commands!() => self.load_plate(command),
            keyed_commands!() => self.run_keyed(ctx, command),
            C::FreeTransform
            | C::LayerClockwise
            | C::LayerCounterClockwise
            | C::LayerHalfTurn
            | C::LayerFlipHorizontal
            | C::LayerFlipVertical
            | C::ImageSize
            | C::CanvasSize
            | C::Upscale
            | C::SkyReplacement
            | C::ImageClockwise
            | C::ImageCounterClockwise
            | C::ImageHalfTurn
            | C::ImageFlipHorizontal
            | C::ImageFlipVertical
            | C::Rasterize => self.run_image_command(ctx, command),
            C::ModeEight | C::ModeSixteen | C::ModeFloat | C::LinearLight => {
                self.run_mode_command(ctx, command);
            }
            C::ModeRgb
            | C::ModeGray
            | C::ModeIndexed
            | C::ModeBitmap
            | C::ModeDuotone
            | C::ModeLab
            | C::ModeCmyk
            | C::ModeMultichannel => self.run_color_mode_command(ctx, command),
            C::ChannelNew
            | C::ChannelNewSpot
            | C::ChannelOptions
            | C::ChannelDuplicate
            | C::ChannelDelete
            | C::ChannelInvert
            | C::SaveSelection
            | C::LoadSelection
            | C::ApplyImage
            | C::Calculations => self.run_channel_command(command),
            C::AssignProfile | C::ConvertProfile | C::ProofColours | C::GamutWarning => {
                self.run_colour_command(command)
            }
            effect_commands!() | C::Invert | C::LastFilter => self.run_effect_command(ctx, command),
            composite_commands!() => self.run_composite_command(ctx, command),
            C::NewLayer
            | C::DuplicateLayer
            | C::DeleteLayer
            | C::MergeDown
            | C::Flatten
            | C::RaiseLayer
            | C::LowerLayer => self.run_layer_command(ctx, command),
            C::LinkLayers
            | C::UnlinkLayers
            | C::AlignLeft
            | C::AlignHCenter
            | C::AlignRight
            | C::AlignTop
            | C::AlignVCenter
            | C::AlignBottom
            | C::DistributeHCenters
            | C::DistributeVCenters
            | C::DistributeHSpacing
            | C::DistributeVSpacing
            | C::LockTransparency
            | C::LockPixels
            | C::LockPosition
            | C::LockAll
            | C::SelectAllLayers
            | C::CopyLayers
            | C::PasteLayers => self.run_arrange_command(command),
            C::Reselect
            | C::LayerViaCopy
            | C::LayerViaCut
            | C::MergeSelected
            | C::MergeVisible
            | C::StampVisible
            | C::StampSelected => self.run_stack_command(ctx, command),
            C::CommandSearch
            | C::Preferences
            | C::NewLayerDialog
            | C::Revert
            | C::SaveCopy
            | C::PlaceFile
            | C::QuickExport
            | C::ExportSlices
            | C::CloseOthers
            | C::CloseAll
            | C::MoveTabLeft
            | C::MoveTabRight
            | C::NextDocument
            | C::PreviousDocument
            | C::NewSnapshot
            | C::DefineBrushTip
            | C::ImportBrushes
            | C::ImportPresets
            | C::ExportBrushes
            | C::AddPattern
            | C::NewPatternTile => self.run_extra_command(ctx, command),
            C::Trap => self.dialog = Some(Dialog::Trap(Default::default())),
            proof_commands!() => self.run_proof_command(command),
            C::ViewFlip
            | C::PatternPreview
            | C::ShowComposite
            | C::ShowChannel1
            | C::ShowChannel2
            | C::ShowChannel3
            | C::ShowChannel4
            | C::Undo
            | C::Redo
            | C::ZoomIn
            | C::ZoomOut
            | C::ZoomFit
            | C::ZoomActual
            | C::ZoomDouble
            | C::ZoomLayers
            | C::PrintSize => {
                self.run_on_tab(ctx, command);
            }
        }
        ctx.request_repaint();
    }

    fn run_on_tab(&mut self, ctx: &Context, command: Command) {
        use Command as C;
        let glide = self.settings.view.animated_zoom;
        let now = glide.then(|| ctx.input(|i| i.time));
        let Some(tab) = self.tab_mut() else {
            return;
        };
        match command {
            C::Undo => tab.undo(),
            C::Redo => tab.redo(),
            C::ZoomIn => tab.view.glide(now, |v| v.step_zoom(true)),
            C::ZoomOut => tab.view.glide(now, |v| v.step_zoom(false)),
            C::ZoomFit => tab.view.fill_window(),
            C::ZoomActual => tab.view.glide(now, View::actual_size),
            C::ZoomDouble => tab.view.glide(now, |v| v.zoom_at(v.area.center(), 2.0)),
            C::ZoomLayers => tab.show_layers(now),
            C::PrintSize => {
                let dpi = tab.doc.info.dpi;
                tab.view.glide(now, |v| v.print_size(dpi));
            }
            C::ViewFlip => tab.view.flip = !tab.view.flip,
            C::PatternPreview => tab.view.tiled = !tab.view.tiled,
            C::ShowComposite if crate::panels::sheets::has(&tab.doc) => tab.show_sheet(None),
            C::ShowComposite => tab.proof.plate = None,
            C::ShowChannel1 => tab.show_plate(0),
            C::ShowChannel2 => tab.show_plate(1),
            C::ShowChannel3 => tab.show_plate(2),
            C::ShowChannel4 => tab.show_plate(3),
            _ => {}
        }
    }
}
