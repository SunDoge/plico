use super::*;
use floem_editor_core::xi_rope::{Rope, rope::Utf16CodeUnitsMetric};
use std::ops::Range;

// xi-rope rounds up inside a surrogate pair. MyGO's text client rounds down.
pub(super) fn boundary(rope: &Rope, offset: usize) -> (usize, usize) {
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

// A fragment of the displayed document paired with the line that shaped it.
// In a diff, a multi-line replacement can leave a visible suffix on a different row.
struct Line<'a> {
    layout: &'a Layout<[u8; 4]>,
    origin: [f32; 2],
    clip: [f32; 4],
    document: Range<usize>,
    local_start: usize,
}

impl CodeEditor {
    fn query_layout(&self) -> Option<(Rope, Range<usize>)> {
        if !self.focused {
            return None;
        }
        let d = self.state.0.lock().unwrap();
        let (revision, _, preedit, anchor, head) = self.cache.as_ref()?;
        if *revision != d.revision
            || preedit != &self.preedit
            || (!preedit.is_empty() && (*anchor, *head) != (d.anchor, d.head))
        {
            return None;
        }
        let replaced = d.range();
        let mut rope = d.buffer.text().clone();
        if !preedit.is_empty() {
            rope.edit(replaced.clone(), preedit.as_str());
        }
        Some((rope, replaced))
    }

    fn ime_lines(&self, replaced: Range<usize>) -> impl Iterator<Item = Line<'_>> {
        let plain = self.lines.iter().enumerate().map(|(index, line)| {
            let y = TOP + line.number as f32 * LINE - self.scroll[1];
            let top = if index == 0 { 0. } else { y.max(0.) };
            let bottom = if index + 1 == self.lines.len() {
                self.size[1]
            } else {
                (y + LINE).min(self.size[1])
            };
            Line {
                layout: &line.layout,
                origin: [GUTTER - self.scroll[0], y],
                clip: [0., top, self.size[0], bottom],
                document: line.start..line.end,
                local_start: 0,
            }
        });
        let projected = self.projected.iter().filter_map(move |line| {
            let mut range = line.bytes.clone();
            let mut local_start = 0;
            if let Some(mark) = &line.preedit {
                range.end = range.start + mark.end + range.end.saturating_sub(replaced.end);
            } else if !self.preedit.is_empty() && range.start > replaced.start {
                if range.end < replaced.end {
                    return None;
                }
                local_start = replaced.end.saturating_sub(range.start);
                range = range.start.max(replaced.end) - replaced.len() + self.preedit.len()
                    ..range.end - replaced.len() + self.preedit.len();
            }
            let [x, y] = self.window_origin;
            let [l, t, r, b] = line.cell.bounds;
            Some(Line {
                layout: &line.layout,
                origin: line.position,
                clip: [l - x, t - y, r - x, b - y],
                document: range,
                local_start,
            })
        });
        plain.chain(projected)
    }

    pub(super) fn query_bounds(
        &self,
        range: Range<usize>,
    ) -> Option<plico::ImeRangeResult<[f32; 4]>> {
        let (rope, replaced) = self.query_layout()?;
        let (a, start) = boundary(&rope, range.start.min(range.end));
        let (b, end) = boundary(&rope, range.start.max(range.end));
        let line = self
            .ime_lines(replaced)
            .find(|l| l.document.start <= a && a <= l.document.end)?;
        let rect = |byte, affinity| {
            Cursor::from_byte_index(
                line.layout,
                byte - line.document.start + line.local_start,
                affinity,
            )
            .geometry(line.layout, 1.)
        };
        let first = rect(
            a,
            if a == b && self.preedit.is_empty() {
                self.affinity_at(a)
            } else {
                Affinity::Downstream
            },
        );
        let [ox, oy] = line.origin;
        let [x, y, bottom] = [
            ox + first.x0 as f32,
            oy + first.y0 as f32,
            oy + first.y1 as f32,
        ];
        let mut right = x + 1.;
        let mut actual = start..start;
        if b > a && b <= line.document.end {
            let last = rect(b, Affinity::Upstream);
            if first.y0 == last.y0 {
                right = right.max(ox + last.x0 as f32);
                actual.end = end;
            }
        }
        let [l, t, r, b] = line.clip;
        (right > l && x < r && bottom > t && y < b).then_some(plico::ImeRangeResult {
            value: [x, y, right, bottom],
            actual_range: Some(actual),
        })
    }

    pub(super) fn query_point(&self, point: Point) -> Option<usize> {
        if !point.x.is_finite() || !point.y.is_finite() {
            return None;
        }
        let (rope, replaced) = self.query_layout()?;
        let x = point.x as f32;
        let y = point.y as f32;
        let line = self.ime_lines(replaced).find(|line| {
            let [left, top, right, bottom] = line.clip;
            x >= left && x < right && y >= top && y < bottom
        })?;
        let local = Cursor::from_point(line.layout, x - line.origin[0], y - line.origin[1]).index();
        if local < line.local_start {
            return None;
        }
        let byte = (line.document.start + (local - line.local_start)).min(line.document.end);
        Some(rope.count::<Utf16CodeUnitsMetric>(byte))
    }
}
