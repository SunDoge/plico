use super::*;
use floem_editor_core::xi_rope::{Rope, rope::Utf16CodeUnitsMetric};
use std::ops::Range;

// xi-rope rounds up inside a surrogate pair. MyGO's text client rounds down.
fn boundary(rope: &Rope, offset: usize) -> (usize, usize) {
    let offset = offset.min(rope.measure::<Utf16CodeUnitsMetric>());
    let byte = rope.count_base_units::<Utf16CodeUnitsMetric>(offset);
    let units = rope.count::<Utf16CodeUnitsMetric>(byte);
    if units > offset {
        (rope.prev_codepoint_offset(byte).unwrap_or(0), units - 2)
    } else {
        (byte, units)
    }
}

impl CodeEditor {
    pub(super) fn query_document(
        &self,
        range: Range<usize>,
    ) -> Option<plico::ImeRangeResult<String>> {
        self.ime_cursor_area()?;
        let d = self.state.0.lock().unwrap();
        let mut rope = d.buffer.text().clone();
        if !self.preedit.is_empty() {
            rope.edit(d.range(), self.preedit.as_str());
        }
        let (a, start) = boundary(&rope, range.start.min(range.end));
        let (b, end) = boundary(&rope, range.start.max(range.end));
        Some(plico::ImeRangeResult {
            value: rope.slice_to_cow(a..b).into_owned(),
            actual_range: Some(start..end),
        })
    }

    pub(super) fn input_method_state(&self) -> Option<plico_renderer::WidgetImeState> {
        let cursor_area = self.ime_cursor_area()?;
        let d = self.state.0.lock().unwrap();
        let rope = d.buffer.text();
        let composing = !self.preedit.is_empty();
        let selected = d.range();
        let (left, right) = if composing {
            (selected.start, selected.end)
        } else {
            (d.head, d.head)
        };
        const MAX: usize = 3999;
        let before = left.min((MAX / 2).max(MAX.saturating_sub(rope.len() - right)));
        let mut from = left - before;
        while from < left && rope.byte_at(from) & 0xc0 == 0x80 {
            from += 1;
        }
        let cursor = left - from;
        let mut end = right.saturating_add(MAX - cursor).min(rope.len());
        while end < rope.len() && rope.byte_at(end) & 0xc0 == 0x80 {
            end -= 1;
        }
        let mut surrounding_text = rope.slice_to_cow(from..left).into_owned();
        surrounding_text.push_str(&rope.slice_to_cow(right..end));
        let anchor = if composing {
            cursor
        } else {
            d.anchor.saturating_sub(from).min(surrounding_text.len())
        };
        let (a, h, marked) = if composing {
            let start = rope.count::<Utf16CodeUnitsMetric>(left);
            let units = |byte| start + self.preedit[..byte].encode_utf16().count();
            (
                units(self.preedit_anchor),
                units(self.preedit_cursor),
                Some(start..units(self.preedit.len())),
            )
        } else {
            (
                rope.count::<Utf16CodeUnitsMetric>(d.anchor),
                rope.count::<Utf16CodeUnitsMetric>(d.head),
                None,
            )
        };
        Some(plico_renderer::WidgetImeState {
            cursor_area,
            surrounding_text,
            surrounding_cursor: cursor,
            surrounding_anchor: anchor,
            selection_utf16: a.min(h)..a.max(h),
            selection_reversed: h < a,
            marked_range_utf16: marked,
            purpose: plico_renderer::WidgetImePurpose::Normal,
            multiline: true,
            completion: false,
            spellcheck: false,
        })
    }
}
