//! Saving and closing the picture in front.

use crate::app::PhotogonApp;
use crate::dialogs::Dialog;
use crate::files::FileRequest;

impl PhotogonApp {
    pub(super) fn request_save(&mut self, choose: bool) {
        if let Some(tab) = self.tab().map(|t| t.id) {
            self.requests.push(FileRequest::Save {
                tab,
                choose,
                close: false,
            });
        }
    }

    /// Closes a tab, asking first if it has unsaved changes.
    pub fn request_close(&mut self, index: usize) {
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        tab.close_channel();
        if tab.modified() {
            self.dialog = Some(Dialog::ConfirmClose { tab: tab.id });
        } else {
            self.close_tab(index);
        }
    }
}
