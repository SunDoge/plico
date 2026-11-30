//! Clipboard formatting for read-only text selections.

pub use plico_platform::effect::ClipboardContent;
use std::{ops::Range, sync::Arc};

/// One selectable text node in document order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedText<'a> {
    /// Index among selectable text nodes belonging to the selection container.
    pub index: usize,
    /// The node's complete displayed text.
    pub text: &'a str,
    /// Selected UTF-8 byte range in `text`.
    pub range: Range<usize>,
}

/// Copy intent for a selectable view that represents a source document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionCopyMode {
    /// Standard copy, with displayed text as the plain alternative.
    Display,
    /// Copy source text via the primary shortcut with Shift.
    Source,
}

pub(crate) type SelectionCopy =
    Arc<dyn Fn(&[SelectedText<'_>], SelectionCopyMode) -> Option<ClipboardContent> + Send + Sync>;

#[doc(hidden)]
#[derive(Default)]
pub struct SelectionMenuLabels {
    pub copy: String,
    pub select_all: String,
    pub copy_source: Option<String>,
}
