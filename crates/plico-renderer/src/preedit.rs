//! Decorations for UTF-8 ranges in text supplied by an input method.
use crate::Scene;
use kurbo::{Affine, Rect};
use peniko::Color;
use std::ops::Range;

/// A decorated range, measured in bytes from the beginning of the preedit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreeditSpan {
    /// Half-open byte range.
    pub range: Range<usize>,
    /// Decoration to paint over the range.
    pub style: PreeditStyle,
}

impl PreeditSpan {
    /// Whether the span covers complete UTF-8 characters.
    pub fn valid_for(&self, text: &str) -> bool {
        !self.range.is_empty() && text.get(self.range.clone()).is_some()
    }
}

impl crate::ImeEvent {
    /// Valid UTF-8 decoration ranges, in the order supplied by the input method.
    pub fn preedit_spans(&self) -> impl Iterator<Item = &PreeditSpan> {
        let (text, spans) = match self {
            Self::StyledPreedit { text, spans, .. } => (text.as_str(), spans.as_slice()),
            _ => ("", &[][..]),
        };
        spans.iter().filter(move |span| span.valid_for(text))
    }
}

/// Role assigned to a segment of the composing text by the input method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreeditStyle {
    /// Conventional composition underline.
    Default,
    /// Unadorned text.
    None,
    /// Current composition segment.
    Active,
    /// A secondary segment.
    Inactive,
    /// Soft background highlight.
    Highlight,
    /// Explicit underline.
    Underline,
    /// Selection background.
    Selection,
    /// Error decoration.
    Incorrect,
}

impl PreeditStyle {
    /// Draw the requested decoration in a text selection rectangle.
    pub fn paint(self, scene: &mut Scene, rect: Rect, transform: Affine, accent: Color) {
        let underline = |height| Rect::new(rect.x0, rect.y1 - height, rect.x1, rect.y1);
        let (shape, color) = match self {
            Self::None => return,
            Self::Default | Self::Underline => (underline(1.), accent),
            Self::Inactive => (underline(1.), accent.multiply_alpha(0.45)),
            Self::Active => (underline(2.), accent),
            Self::Highlight => (rect, accent.multiply_alpha(0.16)),
            Self::Selection => (rect, accent.multiply_alpha(0.28)),
            Self::Incorrect => (underline(2.), Color::from_rgb8(220, 73, 73)),
        };
        scene.fill_transformed(transform, color, &shape);
    }
}
