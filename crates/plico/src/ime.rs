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
    /// Report the exact UTF-16 range used by a native or hosted editor.
    pub fn new(value: T, actual_range: Range<usize>) -> Self {
        Self {
            value,
            actual_range: Some(actual_range),
        }
    }

    /// Transform the payload while preserving the editor's document coordinates.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> ImeRangeResult<U> {
        ImeRangeResult {
            value: f(self.value),
            actual_range: self.actual_range,
        }
    }
}

/// Committed input surrounding an editor's caret, shared by the buffer, widget and host.
/// Document ranges count UTF-16 code units. Surrounding offsets count UTF-8 bytes.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct TextInputSnapshot {
    /// Committed text around the caret, excluding an active preedit range.
    pub surrounding_text: String,
    /// Caret byte offset within `surrounding_text`.
    pub surrounding_cursor: usize,
    /// Selection anchor byte offset within `surrounding_text`.
    pub surrounding_anchor: usize,
    /// Current selection in UTF-16 code units.
    pub selection_utf16: Range<usize>,
    /// Whether the moving end precedes the fixed end.
    pub selection_reversed: bool,
    /// Active preedit range in UTF-16 code units.
    pub marked_range_utf16: Option<Range<usize>>,
    /// Semantic input purpose used by the platform keyboard/IME.
    pub purpose: WidgetImePurpose,
    /// Whether the editor accepts line breaks.
    pub multiline: bool,
    /// Whether completion suggestions are desirable.
    pub completion: bool,
    /// Whether spelling corrections are desirable.
    pub spellcheck: bool,
}

impl TextInputSnapshot {
    /// Native surrounding text must be shorter than 4000 UTF-8 bytes.
    pub const SURROUNDING_BYTES: usize = 3999;

    /// Place a collapsed selection at the end of a complete committed string.
    pub fn at_end(text: impl Into<String>) -> Self {
        let surrounding_text = text.into();
        let end = surrounding_text.encode_utf16().count();
        Self {
            selection_utf16: end..end,
            surrounding_cursor: surrounding_text.len(),
            surrounding_anchor: surrounding_text.len(),
            surrounding_text,
            ..Self::default()
        }
    }

    /// Build the committed context immediately before and after the cursor.
    /// `anchor` is a byte offset in the joined slices, excluding preedit.
    /// Keep half the budget for each side and reuse space at document edges.
    pub fn around(left: &str, right: &str, anchor: usize) -> Self {
        let max = Self::SURROUNDING_BYTES;
        let keep = (max / 2).max(max.saturating_sub(right.len()));
        let from = left.ceil_char_boundary(left.len().saturating_sub(keep));
        let cursor = left.len() - from;
        let after = right.floor_char_boundary(max - cursor);
        let mut surrounding = String::with_capacity(cursor + after);
        surrounding.push_str(&left[from..]);
        surrounding.push_str(&right[..after]);
        Self {
            surrounding_anchor: anchor.saturating_sub(from).min(surrounding.len()),
            surrounding_cursor: cursor,
            surrounding_text: surrounding,
            ..Self::default()
        }
    }
}

/// Target of a text replacement requested by assistive technology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextReplacement {
    All,
    Selection,
}

/// Backend-neutral text-input purpose.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WidgetImePurpose {
    /// General text entry.
    #[default]
    Normal,
    /// Sensitive password entry.
    Password,
    /// Terminal command entry.
    Terminal,
    /// Signed or decimal number entry.
    Number,
    /// Telephone number entry.
    Phone,
    /// URL entry.
    Url,
    /// Email-address entry.
    Email,
    /// Sensitive numeric PIN entry.
    Pin,
    /// Calendar date entry.
    Date,
    /// Time-of-day entry.
    Time,
    /// Combined date and time entry.
    DateTime,
    /// Offer an OS-suggested verification code when supported.
    OneTimeCode {
        /// Request a digit keypad when the code contains only digits.
        numeric: bool,
    },
}
