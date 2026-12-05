//! Viewport queries over positioned inline boxes, following the retained
//! attachment windows in MyGO 1cda950d. Preserve Parley's visual paint order.
use parley::PositionedInlineBox;

#[derive(Default)]
pub(super) struct AttachmentWindows(Vec<Window>);

struct Window {
    suffix_top: f32,
    prefix_top: f32,
    prefix_height: f32,
}

impl AttachmentWindows {
    const BOXES_PER_WINDOW: usize = 32;

    pub(super) fn new(objects: &[PositionedInlineBox]) -> Self {
        if objects.len() <= Self::BOXES_PER_WINDOW {
            return Self::default();
        }

        let mut windows = Vec::with_capacity(objects.len().div_ceil(Self::BOXES_PER_WINDOW));
        let mut prefix_top = f32::NEG_INFINITY;
        let mut prefix_height = 0.0_f32;
        for chunk in objects.chunks(Self::BOXES_PER_WINDOW) {
            let mut top = f32::INFINITY;
            for object in chunk {
                if !object.y.is_finite() || !object.height.is_finite() {
                    return Self::default();
                }
                top = top.min(object.y);
                prefix_top = prefix_top.max(object.y);
                prefix_height = prefix_height.max(object.height);
            }
            windows.push(Window {
                suffix_top: top,
                prefix_top,
                prefix_height,
            });
        }

        // Mixed box heights and bidi visual order can put a later box above
        // an earlier one. The suffix and prefix bounds stay monotonic.
        let mut suffix_top = f32::INFINITY;
        for window in windows.iter_mut().rev() {
            suffix_top = suffix_top.min(window.suffix_top);
            window.suffix_top = suffix_top;
        }
        Self(windows)
    }

    pub(super) fn candidates<'a>(
        &self,
        objects: &'a [PositionedInlineBox],
        origin: f64,
        top: f64,
        bottom: f64,
    ) -> &'a [PositionedInlineBox] {
        if self.0.is_empty() {
            return objects;
        }
        let first = self.0.partition_point(|window| {
            // Add in paint order. Separate maxima conservatively cover every
            // box even when the origin and paragraph coordinates nearly cancel.
            origin + f64::from(window.prefix_top) + f64::from(window.prefix_height) < top
        });
        let end = self
            .0
            .partition_point(|window| origin + f64::from(window.suffix_top) <= bottom);
        if first >= end {
            return &[];
        }
        &objects[first * Self::BOXES_PER_WINDOW..(end * Self::BOXES_PER_WINDOW).min(objects.len())]
    }
}

#[cfg(test)]
#[path = "attachment_windows_tests.rs"]
mod tests;
