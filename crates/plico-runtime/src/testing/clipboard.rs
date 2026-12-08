//! Clipboard integration for the v1 test harness.
use super::*;
use plico::ClipboardContent;

impl<V: HostView> Tester<V> {
    /// Contents of this window's simulated clipboard, if enabled.
    pub fn clipboard(&self) -> Option<&ClipboardContent> {
        self.clipboard.as_ref().map(TestClipboard::content)
    }

    /// Simulate another client replacing the clipboard, enabling it for a manually driven tester.
    pub fn set_clipboard(&mut self, data: ClipboardContent) {
        self.clipboard
            .get_or_insert_with(Default::default)
            .replace(data);
    }

    pub(super) fn dispatch_clipboard_effects(&mut self) -> bool {
        let Some(content) = self.clipboard.as_mut() else {
            return false;
        };
        self.effects
            .extend(std::iter::from_fn(|| self.source.take_effect()));
        let mut handled = false;
        self.effects.retain_mut(|request| {
            if let Some(completion) = content.complete_effect(request) {
                self.source.complete_effect(completion);
                handled = true;
                false
            } else {
                true
            }
        });
        handled
    }
}
