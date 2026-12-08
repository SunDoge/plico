//! Renderer-independent accessibility semantics.
//!
//! This module intentionally proves a small end-to-end contract: publish basic
//! roles, labels, bounds, focus, and common interaction states, then route
//! click/focus actions back to the frame source. It is not yet a complete
//! accessibility implementation.

#![warn(missing_docs)]

mod input_text;
mod live;
mod model;

pub use input_text::{TextCharacterGeometry, plain_text_runs, positioned_text_runs};
pub use live::{LiveAnnouncements, LiveRegions};
pub use model::{
    SemanticAction, SemanticCurrent, SemanticNode, SemanticPopup, SemanticRelations, SemanticRole,
    SemanticSnapshot, SemanticSortDirection, SemanticStates, SemanticText, SemanticTextAttachment,
    SemanticTextGeometry, SemanticTextLayout, SemanticTextLink, SemanticTextRun,
    SemanticToggleState,
};
pub use plico::TextReplacement;
