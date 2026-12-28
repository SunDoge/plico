//! Typed layout and paint values consumed by the renderer.

#![warn(missing_docs)]

pub use plico_text_core::TextAlign;

mod paint;
pub use paint::*;

/// Resolved peniko RGBA color helper from a Plico theme token.
#[inline]
pub fn resolve_color(theme: &plico::Theme, color: plico::Color) -> peniko::Color {
    let [r, g, b, a] = theme.resolve_rgba(color).to_be_bytes();
    peniko::Color::from_rgba8(r, g, b, a)
}

#[cfg(test)]
mod tests;
