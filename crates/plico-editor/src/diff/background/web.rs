use super::{DiffDocument, PendingComparison, SourceText};
use plico_renderer::WakeCallback;

/// Browser hosts without a worker finish each comparison during the declaration.
#[derive(Clone, Default)]
pub(crate) struct ComparisonService {}

impl ComparisonService {
    pub(in crate::diff) fn compare(
        &self,
        text: [SourceText; 2],
        _revision: u64,
    ) -> (DiffDocument, Option<PendingComparison>) {
        (DiffDocument::compare(text, true), None)
    }

    pub(crate) fn set_wake_callback(&self, _wake: WakeCallback) {}

    pub(crate) fn poll(&self) -> bool {
        false
    }

    pub(in crate::diff) fn has_wake_callback(&self) -> bool {
        false
    }
}
