use std::{ops::Range, sync::Arc};

/// A document query result and the UTF-16 range it represents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImeRangeResult<T> {
    /// Text or bounds returned by the editor.
    pub value: T,
    /// Actual half-open document range. Older clients can omit this information.
    pub actual_range: Option<Range<usize>>,
}

impl<T> ImeRangeResult<T> {
    /// Transform the payload while preserving the editor's document coordinates.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> ImeRangeResult<U> {
        ImeRangeResult {
            value: f(self.value),
            actual_range: self.actual_range,
        }
    }
}

/// State supplied by an application-owned editor for native text input.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextInputSnapshot {
    /// Document selection in UTF-16 code units, in document order.
    pub selection: Range<usize>,
    pub selection_reversed: bool,
    /// Document range of active composition, in UTF-16 code units.
    pub marked_range: Option<Range<usize>>,
    /// Committed text near the caret, with UTF-8 byte offsets into the string.
    pub surrounding: String,
    pub surrounding_cursor: usize,
    pub surrounding_anchor: usize,
    /// Candidate window anchor in local border-box coordinates.
    pub caret: Option<[f64; 4]>,
    pub multiline: bool,
}

/// Native text input forwarded to an application-owned editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextClientEdit {
    /// Replace the composition or selection with committed input.
    Commit(String),
    /// Insert pasted text according to the application's editing policy.
    Paste(String),
    /// Update composition. The optional selection uses UTF-16 offsets within the text.
    Preedit {
        text: String,
        selection: Option<Range<usize>>,
    },
    /// Clear composition when the platform disables it or the editor loses focus.
    Unmark,
    /// Delete committed UTF-8 bytes before and after the insertion point.
    DeleteSurrounding {
        before_bytes: usize,
        after_bytes: usize,
    },
}

/// Target of a text replacement requested by assistive technology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextReplacement {
    All,
    Selection,
}

/// The position of one visible character in an application-owned editor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextInputCharacterRect {
    /// UTF-16 start of its grapheme in the committed document.
    pub offset: usize,
    /// Visual line index, including soft wraps. Runs on the same line share it.
    pub line: usize,
    /// Left, top, right and bottom in element-relative logical pixels.
    pub bounds: [f64; 4],
    /// Whether this character belongs to a right-to-left run.
    pub right_to_left: bool,
}

/// The native text input bridge for an application-owned editor.
///
/// Retain the same `Arc` across declarations. The host calls these methods
/// synchronously on the UI thread. The client owns storage, selection, drawing
/// and editing policy. A bounded surrounding-text window is sufficient.
pub trait TextInputClient: Send + Sync {
    fn snapshot(&self) -> TextInputSnapshot;
    fn edit(&self, edit: TextClientEdit);

    /// Text in a document UTF-16 range, including active composition. The
    /// editor can adjust endpoints to text boundaries or decline the query.
    fn ime_text_for_range(&self, _range: Range<usize>) -> Option<String> {
        None
    }

    /// Visible bounds of a UTF-16 range in local border-box coordinates.
    /// A collapsed range can return a zero-width caret.
    fn ime_bounds_for_range(&self, _range: Range<usize>) -> Option<[f64; 4]> {
        None
    }

    /// Query text together with the UTF-16 range actually represented.
    fn ime_query_text(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<crate::ImeRangeResult<String>> {
        self.ime_text_for_range(range)
            .map(|value| crate::ImeRangeResult {
                value,
                actual_range: None,
            })
    }

    /// Query geometry together with the UTF-16 range actually represented.
    fn ime_query_bounds(
        &self,
        range: std::ops::Range<usize>,
    ) -> Option<crate::ImeRangeResult<[f64; 4]>> {
        self.ime_bounds_for_range(range)
            .map(|value| crate::ImeRangeResult {
                value,
                actual_range: None,
            })
    }

    /// Document UTF-16 offset at a point in local border-box coordinates.
    fn ime_character_index_for_point(&self, _point: [f64; 2]) -> Option<usize> {
        None
    }

    /// The committed value to expose to assistive technology.
    /// Keep the default for sensitive text or when the value is unavailable.
    fn accessible_text_value(&self) -> Option<String> {
        None
    }

    /// Revision of the exposed document, stable while only the selection moves.
    /// Return a revision to publish text ranges and receive selection requests.
    fn accessible_text_selection_revision(&self) -> Option<u64> {
        None
    }

    /// Visible geometry for the exposed text at the given document revision.
    /// Return the same snapshot while its positions stay unchanged. Scrolling,
    /// relayout and viewport changes can update it without changing the text revision.
    fn accessible_character_rects(&self, _revision: u64) -> Option<Arc<[TextInputCharacterRect]>> {
        None
    }

    /// Set anchor and head in document UTF-16 units. Return false for a
    /// stale revision or an unsupported selection.
    fn set_accessible_text_selection(&self, _revision: u64, _selection: [usize; 2]) -> bool {
        false
    }

    /// Whether assistive technology can replace the document or selection.
    fn supports_accessible_text_replacement(&self) -> bool {
        false
    }

    /// Apply one edit to the full document or the current committed selection.
    /// The client owns the document range, undo history and composition state.
    fn replace_accessible_text(&self, _range: TextReplacement, _text: &str) {}

    /// Return true to consume an editor key before normal focus navigation.
    fn key(&self, _key: &crate::KeyEvent) -> bool {
        false
    }

    /// Whether the desktop should start a composition session for this editor.
    /// Direct text input and paste still reach the client when this is false.
    fn input_method_enabled(&self) -> bool {
        true
    }
}

#[doc(hidden)]
#[derive(Clone)]
pub struct TextInputBinding {
    pub id: u64,
    pub client: Arc<dyn TextInputClient>,
}
