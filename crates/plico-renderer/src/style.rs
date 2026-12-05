//! Typed layout and paint values consumed by the renderer.

#![warn(missing_docs)]

#[derive(Debug, Clone, serde::Deserialize, PartialEq)]
#[serde(tag = "unit", rename_all = "kebab-case")]
/// Length used by renderer transforms and transform origins.
pub enum IrLength {
    /// Logical-pixel length.
    Px {
        /// Logical-pixel magnitude.
        value: f32,
    },
    /// Parent-relative ratio in `0.0..=1.0` representation.
    Percent {
        /// Parent-relative ratio.
        value: f32,
    },
    /// Automatic value resolved by layout.
    Auto,
}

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
mod sticky;
pub use paint::*;
pub use sticky::StickyInsets;

#[cfg(test)]
mod tests;
