use super::layout::TextLayout;
use kurbo::Rect;
use parley::{Affinity, Cursor, Selection};
use std::ops::Range;

/// Cached bounds for selection rectangles, whose line metrics are defined by
/// Parley. Unlike glyph ink, these rectangles cannot overflow these bounds.
#[derive(Default)]
pub(super) struct SelectionLines(Vec<[f32; 2]>);

pub(super) type BackgroundSpan = (Range<usize>, u32, bool);

impl SelectionLines {
    pub(super) fn new(layout: &TextLayout) -> Self {
        if layout.len() <= 32 {
            return Self::default();
        }
        let mut prefix_bottom = f32::NEG_INFINITY;
        let mut bounds: Vec<_> = layout
            .lines()
            .map(|line| {
                let m = line.metrics();
                prefix_bottom = prefix_bottom.max(m.block_max_coord.max(m.content_block_max_coord));
                [
                    m.block_min_coord.min(m.content_block_min_coord),
                    prefix_bottom,
                ]
            })
            .collect();
        let mut suffix_top = f32::INFINITY;
        for [top, _] in bounds.iter_mut().rev() {
            suffix_top = suffix_top.min(*top);
            *top = suffix_top;
        }
        Self(bounds)
    }

    fn line_range(&self, y: &Range<f64>) -> Range<usize> {
        let first = self
            .0
            .partition_point(|&[_, bottom]| f64::from(bottom) < y.start);
        let end = self.0.partition_point(|&[top, _]| f64::from(top) <= y.end);
        first..end
    }

    /// Cull logical spans by their byte ranges. Keep neighboring lines and
    /// touching endpoints to account for caret affinity and cluster boundaries.
    /// Spans must come from nonoverlapping runs in document order.
    pub(super) fn visible_spans<'a, T>(
        &self,
        layout: &TextLayout,
        spans: &'a [T],
        y: &Range<f64>,
        range: impl Fn(&T) -> &Range<usize>,
    ) -> &'a [T] {
        if spans.is_empty() || self.0.is_empty() {
            return spans;
        }
        let visible = self.line_range(y);
        if visible.is_empty() {
            return &[];
        }
        let first = layout
            .get(visible.start.saturating_sub(1))
            .unwrap()
            .text_range();
        let last = layout
            .get(visible.end.min(layout.len() - 1))
            .unwrap()
            .text_range();
        let start = spans.partition_point(|span| range(span).end < first.start);
        let len = spans[start..].partition_point(|span| range(span).start <= last.end);
        &spans[start..start + len]
    }

    /// Keep the visible lines inside the original selection. If a selection
    /// crosses a viewport edge, move that endpoint to an offscreen line so
    /// Parley still treats the visible lines as interior lines. That preserves
    /// its bidi boundary handling, inline boxes and hard-break whitespace.
    pub(super) fn geometry_in(
        &self,
        layout: &TextLayout,
        bytes: Range<usize>,
        y: Range<f64>,
        mut visit: impl FnMut(Rect),
    ) {
        let mut start = Cursor::from_byte_index(layout, bytes.start, Affinity::Downstream);
        let mut end = Cursor::from_byte_index(layout, bytes.end, Affinity::Upstream);
        if !self.0.is_empty() {
            let Range {
                start: first,
                end: last,
            } = self.line_range(&y);
            if first >= last {
                return;
            }
            if let Some(prev) = first.checked_sub(1).and_then(|index| layout.get(index)) {
                let guard =
                    Cursor::from_byte_index(layout, prev.text_range().start, Affinity::Downstream);
                let first_top = layout.get(first).unwrap().metrics().block_min_coord;
                if start.index() < guard.index()
                    && guard.index() < end.index()
                    && cursor_line_y(start, layout) < first_top
                    && cursor_line_y(guard, layout) < first_top
                {
                    start = guard;
                }
            }
            if let Some(next) = layout.get(last) {
                let guard =
                    Cursor::from_byte_index(layout, next.text_range().start, Affinity::Downstream);
                let last_bottom = layout.get(last - 1).unwrap().metrics().block_max_coord;
                if end.index() > guard.index()
                    && guard.index() > start.index()
                    && cursor_line_y(end, layout) >= last_bottom
                    && cursor_line_y(guard, layout) >= last_bottom
                {
                    end = guard;
                }
            }
        }
        Selection::new(start, end).geometry_with(layout, |rect, _| {
            if rect.y1 >= y.start && rect.y0 <= y.end {
                visit(Rect::new(rect.x0, rect.y0, rect.x1, rect.y1));
            }
        });
    }
}

fn cursor_line_y(cursor: Cursor, layout: &TextLayout) -> f32 {
    let rect = cursor.geometry(layout, 0.);
    ((rect.y0 + rect.y1) * 0.5) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use parley::{
        Alignment, AlignmentOptions, InlineBox, InlineBoxKind, StyleProperty, VerticalAlign,
    };
    use plico_renderer::TextContext;

    #[test]
    fn viewport_selection_matches_full_parley_geometry() {
        let sample = "\u{200b}big café עברית العربية emoji🙂 e\u{301}  \n";
        for text in [sample.repeat(64), sample.replace('\n', " ").repeat(64)] {
            let mut context = TextContext::new();
            let mut builder =
                context
                    .layout_cx
                    .ranged_builder(&mut context.font_cx, &text, 1., false);
            builder.push_default(StyleProperty::FontSize(13.));
            for (id, (start, word)) in text.match_indices("\u{200b}big").enumerate() {
                builder.push(StyleProperty::FontSize(23.), start..start + word.len());
                builder.push_inline_box(InlineBox {
                    id: id as u64,
                    index: start,
                    width: 18.,
                    height: 25.,
                    kind: InlineBoxKind::InFlow,
                    baseline: None,
                    vertical_align: VerticalAlign::BASELINE,
                });
            }
            let mut layout = builder.build(&text);
            layout.break_all_lines(Some(140.));
            layout.align(Alignment::Center, AlignmentOptions::default());
            let lines = SelectionLines::new(&layout);
            assert!(layout.len() > 32);
            let inner = layout.get(26).unwrap().text_range().start
                ..layout.get(layout.len() - 20).unwrap().text_range().end;
            let tail = text.char_indices().rev().nth(25).unwrap().0;
            for bytes in [0..text.len(), 12..tail, inner] {
                let full = Selection::new(
                    Cursor::from_byte_index(&layout, bytes.start, Affinity::Downstream),
                    Cursor::from_byte_index(&layout, bytes.end, Affinity::Upstream),
                )
                .geometry(&layout);
                for top in (-10..layout.height() as i32 + 15).step_by(19) {
                    let y = f64::from(top) + 0.25..f64::from(top) + 36.75;
                    let expected: Vec<_> = full
                        .iter()
                        .filter(|(rect, _)| rect.y1 >= y.start && rect.y0 <= y.end)
                        .map(|(rect, _)| Rect::new(rect.x0, rect.y0, rect.x1, rect.y1))
                        .collect();
                    let mut actual = Vec::new();
                    lines.geometry_in(&layout, bytes.clone(), y, |rect| actual.push(rect));
                    assert_eq!(actual, expected, "range {bytes:?} at viewport top {top}");
                }
            }
        }
    }

    #[test]
    #[ignore = "manual CPU benchmark for viewport selection geometry"]
    fn benchmark_viewport_selection() {
        use std::{hint::black_box, time::Instant};

        let text = "Plico café עברית العربية 漢字 🙂 ".repeat(25_000);
        let mut context = TextContext::new();
        let layout = plico_renderer::text::layout_text_styled_with_spacing(
            &mut context,
            text.clone().into(),
            13.,
            400.,
            false,
            0.,
            None,
            plico_renderer::style::TextAlign::Start,
            [255; 4],
            std::sync::Arc::from([]),
            None,
            Some(432.),
        );
        let unindexed = SelectionLines::default();
        let indexed = SelectionLines::new(&layout);
        let mut samples = [Vec::new(), Vec::new()];
        for step in 0..120 {
            let top = f64::from(layout.height()) * f64::from(step + 1) / 122.;
            let mut count = [0; 2];
            for run in 0..2 {
                let index = (step % 2) as usize ^ run;
                let path = [&unindexed, &indexed][index];
                let start = Instant::now();
                path.geometry_in(&layout, 0..text.len(), top..top + 240., |rect| {
                    black_box(rect);
                    count[index] += 1;
                });
                samples[index].push(start.elapsed());
            }
            assert_eq!(count[0], count[1]);
            assert!(count[1] > 0);
        }
        for sample in &mut samples {
            sample.sort_unstable();
        }
        eprintln!(
            "{} wrapped lines | full p50 {:.3?} p95 {:.3?} | indexed p50 {:.3?} p95 {:.3?}",
            layout.len(),
            samples[0][60],
            samples[0][113],
            samples[1][60],
            samples[1][113]
        );
    }
}

#[cfg(test)]
mod background_tests;
