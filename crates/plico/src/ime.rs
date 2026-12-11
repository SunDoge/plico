use std::ops::Range;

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

/// Target of a text replacement requested by assistive technology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextReplacement {
    All,
    Selection,
}
