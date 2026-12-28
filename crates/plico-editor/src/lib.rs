//! Host-owned code editing backed by Floem's independent editing core.
//! The public API intentionally exposes no Floem types.
#![forbid(unsafe_code)]
mod composition;
mod diff;
mod document;
mod index;
mod semantic;
pub use semantic::SemanticToken;
mod projection;
pub mod richtext;
mod widget;
pub use diff::{
    DiffAnnotation, DiffDocument, DiffHunk, DiffIndicators, DiffInline, DiffLayout, DiffLineRange,
    DiffReviewAction, DiffReviewRequest, DiffReviewResult, DiffSide, DiffState, DiffViewResponse,
    retained as retained_diff,
};
pub use document::CodeEditorState;
pub use widget::{CodeEditor, EditorViewport, ViewportSnapshot};
