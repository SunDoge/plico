//! Pango unions individual run boxes, even with an absolute line-height attribute.
//! For uniform explicit heights use the primary font's baseline for every line,
//! as in MyGO's ExactLineHeight. Keep Pango's positioning for mixed leading.
use super::{LayoutSpan, UNIT};
use pango::prelude::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Leading {
    Native,
    Fixed { height: f64, baseline: f64 },
}

impl Leading {
    pub fn new(
        context: &pango::Context,
        font: &pango::FontDescription,
        scale: f64,
        height: Option<f64>,
        spans: &[LayoutSpan],
    ) -> Self {
        let Some(height) = height else {
            return Self::Native;
        };
        if spans
            .iter()
            .any(|s| s.line_height.is_some_and(|h| h != height))
        {
            return Self::Native;
        }
        let Some(primary) = context.load_font(font) else {
            return Self::Native;
        };
        let metrics = primary.metrics(None);
        let delta = f64::from(metrics.ascent() - metrics.descent()) / UNIT / scale;
        Self::Fixed {
            height,
            baseline: (height + delta) * 0.5,
        }
    }

    pub fn bounds(self, index: usize, rect: &pango::Rectangle, scale: f64) -> [f64; 2] {
        match self {
            Self::Native => [
                rect.y() as f64 / UNIT / scale,
                rect.height() as f64 / UNIT / scale,
            ],
            Self::Fixed { height, .. } => [index as f64 * height, height],
        }
    }

    // Let Pango resolve the inline coordinate (including bidi and alignment)
    // on the corresponding line in its unmodified layout.
    pub fn native_y(self, layout: &pango::Layout, y: f64, scale: f64) -> Option<i32> {
        match self {
            Self::Native => Some((y * scale * UNIT) as i32),
            Self::Fixed { height, .. } => {
                let count = layout.line_count();
                if count <= 1 {
                    return Some(0);
                }
                let index = ((y / height).floor() as i32).clamp(0, count - 1);
                let start = layout.line_readonly(index)?.start_index();
                let rect = layout.index_to_pos(start);
                Some(rect.y() + rect.height() / 2)
            }
        }
    }
}
