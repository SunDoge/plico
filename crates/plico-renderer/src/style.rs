//! Typed layout and paint values consumed by the renderer.

#![warn(missing_docs)]

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
/// Resolved horizontal alignment for shaped text.
pub enum TextAlign {
    #[default]
    /// Start edge determined by writing direction.
    Start,
    /// Center each line in its available width.
    Center,
    /// End edge determined by writing direction.
    End,
    /// Expand inter-word spacing to fill each eligible line.
    Justify,
}

mod paint;
pub use paint::*;

#[cfg(test)]
mod tests;
