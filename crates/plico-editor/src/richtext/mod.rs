//! Attributed text and document editing following MyGO's ui/richtext.
mod document;
mod editor;
mod html;
mod markdown;
mod markdown_shortcuts;
mod rtf;
mod sequence;
mod text;

pub use document::{Document, FormatState, Formatting, InlineFormat};
pub use editor::RichTextEditor;
pub use text::{
    Attachment, Attributes, ListKind, OBJECT_REPLACEMENT, Paragraph, ParagraphStyle, Run, Text,
};
