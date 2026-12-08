//! Clipboard formatting for read-only text selections.

pub use plico_platform::effect::ClipboardContent;
use std::{ops::Range, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;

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

/// Snap a byte offset to the preceding extended-grapheme boundary.
pub fn grapheme_floor(text: &str, byte: usize) -> usize {
    if byte >= text.len() {
        return text.len();
    }
    text.grapheme_indices(true)
        .take_while(|(i, _)| *i <= byte)
        .last()
        .map_or(0, |(i, _)| i)
}
/// Expand a hit to a UAX #29 word or, for a third click, a hard-break paragraph.
pub fn unit_range(text: &str, byte: usize, unit: u8) -> Range<usize> {
    let byte = grapheme_floor(text, byte);
    let range = if unit == 3 {
        let start = text[..byte]
            .char_indices()
            .rev()
            .find(|(_, c)| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
            .map_or(0, |(i, c)| i + c.len_utf8());
        let end = text[byte..]
            .char_indices()
            .find(|(_, c)| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
            .map_or(text.len(), |(i, _)| byte + i);
        start..end
    } else {
        text.split_word_bound_indices()
            .find(|(start, word)| byte < start + word.len())
            .or_else(|| text.split_word_bound_indices().next_back())
            .map_or(0..0, |(start, word)| start..start + word.len())
    };
    let start = text
        .grapheme_indices(true)
        .take_while(|(i, _)| *i <= range.start)
        .last()
        .map_or(0, |(i, _)| i);
    let end = text
        .grapheme_indices(true)
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
        .find(|i| *i >= range.end)
        .unwrap_or(text.len());
    start..end
}

/// MyGO edge auto-scroll speed at 60 Hz (ui/dragselect.go).
pub fn edge_scroll_speed(at: f32, start: f32, end: f32) -> f32 {
    let edge = 32_f32.min((end - start) * 0.5);
    if at < start + edge {
        -(start + edge - at).min(64.) * 0.5
    } else if at > end - edge {
        (at - (end - edge)).min(64.) * 0.5
    } else {
        0.
    }
}
