//! Typed layout and paint values consumed by the renderer.

#![warn(missing_docs)]

pub use plico_text::TextAlign;

mod paint;
pub use paint::*;

#[cfg(test)]
mod tests;
