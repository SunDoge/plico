//! Built-in editor queries follow MyGO ui/editor_input.go at 74c3f26d.
use super::*;
use std::ops::Range;
use unicode_segmentation::GraphemeCursor;

impl Adapter {
    fn input_query_geometry(&self, engine: &Engine) -> Option<(Entity, &Geometry, &str)> {
        let entity = self.focused?;
        if !Self::input_takes_text(engine, entity) || !self.modal_allows(engine, entity) {
            return None;
        }
        let (buffer, _) = engine.input(entity)?;
        let geometry = self.input_layouts.get(&entity)?;
        if buffer.is_secret() || geometry.key.revision != buffer.revision() {
            return None;
        }
        Some((entity, geometry, geometry.ime_text.as_deref().unwrap_or("")))
    }

    pub(crate) fn input_index_at(&self, engine: &Engine, point: Point) -> Option<usize> {
        let (entity, _, text) = self.input_query_geometry(engine)?;
        if !point.x.is_finite() || !point.y.is_finite() {
            return None;
        }
        let (byte, _) = self.input_position(entity, point)?;
        // The empty editor shapes its placeholder, but its only document offset is zero.
        Some(text.get(..byte.min(text.len()))?.encode_utf16().count())
    }

    pub(crate) fn input_range_bounds(
        &self,
        engine: &Engine,
        range: Range<usize>,
    ) -> Option<plico::ImeRangeResult<[f64; 4]>> {
        let (entity, geometry, text) = self.input_query_geometry(engine)?;
        let (byte, start) = utf16_boundary(text, range.start);
        let mut actual = start..start;
        let mut bounds = geometry.layout.caret_rect(byte)?;
        if range.end > start && byte < text.len() {
            let boundary = GraphemeCursor::new(byte, text.len(), true)
                .next_boundary(text, 0)
                .ok()??;
            let (length, units) = utf16_boundary(&text[byte..boundary], range.end - start);
            if length != 0
                && let Some(rect) = geometry.layout.selection_rects(byte..byte + length).first()
            {
                bounds = *rect;
                actual.end += units;
            }
        }
        let [x0, y0, x1, y1] = bounds;
        let local = [
            x0 - geometry.offset,
            y0 + geometry.y,
            x1 - geometry.offset,
            y1 + geometry.y,
        ];
        let [l, t, r, b] = geometry.key.clip;
        if local[2] <= l || local[0] >= r || local[3] <= t || local[1] >= b {
            return None;
        }
        let id = self.backend_id(entity)?;
        let node = &self.placed[*self.placed_indices.get(&id)?];
        let [x, y] = node.content_origin.map(f64::from);
        let [x0, y0, x1, y1] = local.map(f64::from);
        let value = self.visual_rect(id, [x + x0, y + y0, x + x1, y + y1])?;
        let [l, t, r, b] = self.visible_bounds(id)?.map(f64::from);
        (value[2] > l && value[0] < r && value[3] > t && value[1] < b).then_some(
            plico::ImeRangeResult {
                value,
                actual_range: Some(actual),
            },
        )
    }
}

/// UTF-8 byte offset and actual UTF-16 offset, rounded down at a surrogate pair.
fn utf16_boundary(text: &str, requested: usize) -> (usize, usize) {
    let mut units = 0;
    for (byte, ch) in text.char_indices() {
        if requested - units < ch.len_utf16() {
            return (byte, units);
        }
        units += ch.len_utf16();
    }
    (text.len(), units)
}
