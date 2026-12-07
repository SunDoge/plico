//! Host-owned code editing backed by Floem's independent editing core.
//! The public API intentionally exposes no Floem types.
#![forbid(unsafe_code)]
mod diff;
mod document;
mod projection;
pub mod richtext;
mod widget;
pub use diff::retained as retained_diff;
pub use diff::{
    DiffAnnotation, DiffDocument, DiffHunk, DiffIndicators, DiffInline, DiffLayout, DiffLineRange,
    DiffReviewAction, DiffReviewRequest, DiffReviewResult, DiffSide, DiffState, DiffViewResponse,
    diff_view, diff_view_with_annotations,
};
pub use document::CodeEditorState;
pub use widget::CodeEditor;
