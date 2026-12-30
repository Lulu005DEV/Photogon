//! Export, Scripts and Open as Smart Object in the File menu, and Auto-Align
//! and Auto-Blend Layers.

use photogon_core::io::Parts;

use super::Command;
use crate::app::PhotogonApp;
use crate::dialogs::{AlignDialog, BlendDialog, Dialog, FitDialog, PrefsPage, ToFiles, WebDialog};
use crate::files::{FileRequest, linked};

pub fn enabled(command: Command, app: &PhotogonApp) -> bool {
    use Command as C;
    let tab = app.tab();
    match command {
        C::ReplaceContents | C::EditContents | C::UpdateLinked | C::EmbedLinked => {
            linked::enabled(command, app)
        }
        C::OpenAsSmart | C::OpenAs | C::ExportPreferences | C::LoadStack => true,
        C::Photomerge | C::MergeHdr | C::ContactSheet | C::PdfPresentation => true,
        C::FitImage | C::CropPhotos => {
            !app.jobs.is_busy() && app.preview.is_none() && tab.is_some()
        }
        C::ExportArtboards => tab.is_some_and(|t| !t.doc.artboards().is_empty()),
        C::CompsToFiles => tab.is_some_and(|t| !t.doc.extras.comps.is_empty()),
        C::AutoAlign | C::AutoBlend => {
            let usable = |t: &&crate::session::Tab| crate::stacking::chosen(t).len() > 1;
            !app.jobs.is_busy() && app.preview.is_none() && tab.filter(usable).is_some()
        }
        _ => tab.is_some(),
    }
}

impl PhotogonApp {
    pub(super) fn run_file_more(&mut self, ctx: &egui::Context, command: Command) {
        use Command as C;
        let parts =
            |app: &Self, what| ToFiles::new(app, what).map(|d| Dialog::ToFiles(Box::new(d)));
        match command {
            C::PlaceLinked => self.requests.push(FileRequest::Place { linked: true }),
            C::EditContents => self.edit_contents(ctx),
            C::ReplaceContents => self.requests.push(FileRequest::ReplaceContents),
            C::UpdateLinked => self.requests.push(FileRequest::UpdateLinked),
            C::EmbedLinked => self.embed_linked(),
            C::OpenAsSmart => self.requests.push(FileRequest::OpenSmart),
            C::OpenAs => self.requests.push(FileRequest::OpenAs),
            C::SaveForWeb => {
                self.dialog = WebDialog::new(self).map(|d| Dialog::Web(Box::new(d)));
            }
            C::ExportPreferences => {
                self.open_preferences(PrefsPage::Export);
            }
            C::ExportArtboards => self.dialog = parts(self, Parts::Artboards),
            C::CompsToFiles => self.dialog = parts(self, Parts::Comps),
            C::LayersToFiles => {
                let what = Parts::Layers {
                    visible_only: false,
                };
                self.dialog = parts(self, what);
            }
            C::LoadStack => self.dialog = Some(Dialog::Stack(Box::default())),
            C::Photomerge => self.dialog = Some(Dialog::Photomerge(Box::default())),
            C::MergeHdr => self.dialog = Some(Dialog::Hdr(Box::default())),
            C::ContactSheet => self.dialog = Some(Dialog::Sheet(Box::default())),
            C::PdfPresentation => self.dialog = Some(Dialog::Slides(Box::default())),
            C::FitImage => self.dialog = Some(Dialog::Fit(FitDialog::for_app(self))),
            C::CropPhotos => self.crop_photos(ctx),
            C::AutoAlign => self.dialog = Some(Dialog::Align(AlignDialog::default())),
            C::AutoBlend => self.dialog = Some(Dialog::Blend(BlendDialog::default())),
            _ => {}
        }
    }
}
