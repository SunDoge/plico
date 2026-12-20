//! Shared text contracts. Keep native backends in plico-text so layout and
//! rendering can compile independently of platform bindings.
#![warn(missing_docs)]

mod fixed;
mod font;
mod heights;
mod paragraph;

pub use fixed::FixedTextEngine;
pub use font::FontAsset;
pub use heights::ParagraphHeights;
pub use paragraph::*;
