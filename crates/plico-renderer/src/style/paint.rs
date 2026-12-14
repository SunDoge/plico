use super::TextAlign;
use peniko::Color;
use std::sync::Arc;

/// Logical corner radii in clockwise order, starting at the top left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CornerRadii {
    /// Top-left radius.
    pub top_left: f32,
    /// Top-right radius.
    pub top_right: f32,
    /// Bottom-right radius.
    pub bottom_right: f32,
    /// Bottom-left radius.
    pub bottom_left: f32,
}

impl CornerRadii {
    /// Create four equal corner radii.
    #[must_use]
    pub const fn uniform(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        }
    }

    /// Round only the two corners on the outside of a joined segment.
    pub const fn outside(radius: f32, right: bool) -> Self {
        let (left, right) = if right { (0., radius) } else { (radius, 0.) };
        Self {
            top_left: left,
            top_right: right,
            bottom_right: right,
            bottom_left: left,
        }
    }

    /// Return the largest corner radius.
    #[must_use]
    pub fn max(self) -> f32 {
        self.top_left
            .max(self.top_right)
            .max(self.bottom_right)
            .max(self.bottom_left)
    }

    /// Inset every corner, clamping at zero.
    #[must_use]
    pub fn inset(self, amount: f32) -> Self {
        Self {
            top_left: (self.top_left - amount).max(0.0),
            top_right: (self.top_right - amount).max(0.0),
            bottom_right: (self.bottom_right - amount).max(0.0),
            bottom_left: (self.bottom_left - amount).max(0.0),
        }
    }

    /// Inset each corner by the larger of its adjacent box-edge insets.
    ///
    /// This maps a rounded border box onto an inner content box. A content
    /// corner that is already past either curved edge becomes square instead
    /// of incorrectly clipping native widget paint a second time.
    #[must_use]
    pub fn inset_sides(self, [top, right, bottom, left]: [f32; 4]) -> Self {
        Self {
            top_left: (self.top_left - left.max(top)).max(0.0),
            top_right: (self.top_right - right.max(top)).max(0.0),
            bottom_right: (self.bottom_right - right.max(bottom)).max(0.0),
            bottom_left: (self.bottom_left - left.max(bottom)).max(0.0),
        }
    }

    /// Expand every corner, clamping at zero.
    #[must_use]
    pub fn expand(self, amount: f32) -> Self {
        Self {
            top_left: (self.top_left + amount).max(0.0),
            top_right: (self.top_right + amount).max(0.0),
            bottom_right: (self.bottom_right + amount).max(0.0),
            bottom_left: (self.bottom_left + amount).max(0.0),
        }
    }

    /// Convert to the tuple order expected by Kurbo.
    #[must_use]
    pub fn as_f64_tuple(self) -> (f64, f64, f64, f64) {
        (
            f64::from(self.top_left),
            f64::from(self.top_right),
            f64::from(self.bottom_right),
            f64::from(self.bottom_left),
        )
    }
}

pub use plico::CursorStyle;

/// Resolved text and background values for native paragraph and widget styling.
#[derive(Clone)]
pub struct Paint {
    /// Resolved background fill.
    pub background: Option<Color>,
    /// Host-owned plain text content.
    pub text: Option<Arc<str>>,
    /// Styled byte ranges within [`Self::text`].
    pub text_runs: Arc<[crate::text::TextRun]>,
    /// Resolved foreground/text color.
    pub text_color: Color,
    /// Resolved font size in logical pixels.
    pub font_size: f32,
    /// Resolved numeric CSS font weight.
    pub font_weight: f32,
    /// Whether text uses an italic face or synthetic skew.
    pub font_italic: bool,
    /// Resolved additional spacing between glyphs in logical pixels.
    pub letter_spacing: f32,
    /// `(value, relative)` where relative means a font-size multiplier.
    /// `None` means CSS `normal` (engine default metrics).
    pub line_height: Option<(f32, bool)>,
    /// Whether normal line wrapping is allowed (resolved `white-space`).
    pub wrap_text: bool,
    /// Whether a constrained single line is shortened with an ellipsis.
    pub text_ellipsis: bool,
    /// Maximum rendered text lines; zero means unlimited.
    pub text_max_lines: u32,
    /// Whether a multiline clamp clips instead of appending an ellipsis.
    pub text_clip_lines: bool,
    /// Resolved horizontal text alignment.
    pub text_align: TextAlign,
    /// Resolved font family (`None` = parley default sans-serif).
    pub font_family: Option<Arc<str>>,
    /// Shape digits with OpenType tabular figures (`tnum`).
    pub tabular_nums: bool,
}

impl Default for Paint {
    fn default() -> Self {
        Self {
            background: None,
            text: None,
            text_runs: Arc::default(),
            text_color: Color::BLACK,
            font_size: 16.,
            font_weight: 400.,
            font_italic: false,
            letter_spacing: 0.,
            line_height: None,
            wrap_text: true,
            text_ellipsis: false,
            text_max_lines: 0,
            text_clip_lines: false,
            text_align: TextAlign::Start,
            font_family: None,
            tabular_nums: false,
        }
    }
}
