use super::Geometry;
use plico::TextBuffer;
use plico_renderer::paragraph::VisualCaret;
use std::ops::Range;

impl Geometry {
    pub(super) fn caret_at(&self, byte: usize) -> Option<[f32; 4]> {
        if byte == self.selection[0]
            && let Some(upstream) = self.visual_upstream
        {
            return self
                .layout
                .visual_rect(VisualCaret { byte, upstream })
                .or_else(|| self.layout.caret_rect(byte));
        }
        self.layout.caret_rect(byte)
    }

    pub(super) fn move_horizontal(&self, buffer: &TextBuffer, right: bool, extend: bool) {
        let (head, anchor) = buffer.selection_bytes();
        let (mut ranges, affinity) = buffer.visual_selection().unwrap_or_else(|| {
            let ranges = if head == anchor {
                Vec::new()
            } else {
                std::iter::once(head.min(anchor)..head.max(anchor)).collect()
            };
            (ranges, [false; 2])
        });
        let head = VisualCaret {
            byte: head,
            upstream: affinity[0],
        };
        let anchor = VisualCaret {
            byte: anchor,
            upstream: affinity[1],
        };
        let next = if !extend && !ranges.is_empty() {
            let head_rect = self.layout.visual_rect(head);
            let anchor_rect = self.layout.visual_rect(anchor);
            let head_first = match (head_rect, anchor_rect) {
                (Some(h), Some(a)) if (h[1] - a[1]).abs() < 0.01 => h[0] < a[0],
                _ => head.byte < anchor.byte,
            };
            if head_first != right { head } else { anchor }
        } else {
            let Some((next, crossed)) = self.layout.visual_step(head, right) else {
                return;
            };
            if extend && !crossed.is_empty() {
                toggle_range(&mut ranges, crossed);
            }
            next
        };
        let anchor = if extend {
            anchor
        } else {
            ranges.clear();
            next
        };
        buffer.select_visual(
            next.byte,
            anchor.byte,
            [next.upstream, anchor.upstream],
            ranges,
        );
    }
}

// Crossing a grapheme adds it when extending the gesture and removes it
// when retracing it. Adjacent logical pieces merge even across bidi runs.
fn toggle_range(ranges: &mut Vec<Range<usize>>, crossed: Range<usize>) {
    let mut edges: Vec<_> = ranges
        .drain(..)
        .chain(std::iter::once(crossed))
        .flat_map(|r| [r.start, r.end])
        .collect();
    edges.sort_unstable();
    let mut i = 0;
    let mut start = None;
    while i < edges.len() {
        let edge = edges[i];
        let count = edges[i..].partition_point(|&x| x == edge);
        if count % 2 == 1 {
            if let Some(from) = start.take() {
                ranges.push(from..edge);
            } else {
                start = Some(edge);
            }
        }
        i += count;
    }
}
