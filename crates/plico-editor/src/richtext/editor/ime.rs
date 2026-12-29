//! Native document queries following MyGO ui/richtext/ime.go.
use super::{RichTextEditor, WidgetImeState, layout::byte_at, ordered};
use std::ops::Range;

impl RichTextEditor {
    pub(super) fn query_document(
        &self,
        range: Range<usize>,
    ) -> Option<plico::ImeRangeResult<String>> {
        if self.read_only || !self.focused {
            return None;
        }
        let text = self.view().text;
        let (a, start) = text.utf16_boundary(range.start.min(range.end));
        let (b, end) = text.utf16_boundary(range.start.max(range.end));
        Some(plico::ImeRangeResult::new(text.text_in(a..b), start..end))
    }

    /// The shaped document includes the virtual replacement during preedit.
    /// Native queries can arrive between an edit and the next layout.
    pub(super) fn query_layout(&self) -> Option<&super::Text> {
        if self.read_only || !self.focused || self.size[0] <= 0. {
            return None;
        }
        let shown = self.shown.as_ref()?;
        let (current, _, selection) = self.document.accessibility_snapshot();
        let matches = match &self.prepared_composition {
            Some((base, replaced, mark)) => {
                base.same(&current) && *replaced == selection && *mark == self.composition.text
            }
            None => self.composition.text.is_empty() && shown.same(&current),
        };
        matches.then_some(shown)
    }

    pub(super) fn query_bounds(
        &self,
        range: Range<usize>,
    ) -> Option<plico::ImeRangeResult<[f32; 4]>> {
        use parley::Affinity;
        let text = self.query_layout()?;
        let (a, start) = text.utf16_boundary(range.start.min(range.end));
        let (b, end) = text.utf16_boundary(range.start.max(range.end));
        let (index, base, _) = text.locate(a);
        let shaped = self.shaped(index)?;
        let affinity =
            if a == b && self.composition.text.is_empty() && self.document.selection()[1] == a {
                self.affinity
            } else {
                Affinity::Downstream
            };
        let cursor = shaped.cursor(a - base, affinity);
        let rect = cursor.geometry(&shaped.layout, 1.);
        let x = shaped.left + rect.x0 as f32;
        let origin = self.vertical_origin(index, shaped);
        let y = origin + rect.y0 as f32;
        let bottom = origin + rect.y1 as f32;
        if bottom <= 0. || y >= self.size[1] {
            return None;
        }
        let mut right = x + 1.;
        let mut actual = start..start;
        if b > a && text.locate(b).0 == index {
            let last = shaped
                .cursor(b - base, Affinity::Upstream)
                .geometry(&shaped.layout, 1.);
            if last.y0 == rect.y0 {
                right = right.max(shaped.left + last.x0 as f32);
                actual.end = end;
            }
        }
        Some(plico::ImeRangeResult::new([x, y, right, bottom], actual))
    }

    pub(super) fn input_method_state(&self) -> Option<WidgetImeState> {
        if self.read_only || !self.focused {
            return None;
        }
        let cursor_area = self.caret?;
        let (text, selection) = self.document.view_snapshot();
        let [anchor, head] = selection;
        let selected = ordered(selection);
        let composing = !self.composition.text.is_empty();
        let (left, right) = if composing {
            (selected.start, selected.end)
        } else {
            (head, head)
        };
        // Limit the rope slices before allocating, even for a document-wide selection.
        let start = left.saturating_sub(1024);
        let end = right.saturating_add(1024).min(text.len());
        let before = text.text_in(start..left);
        let after = text.text_in(right..end);
        let caret = before.len();
        let anchor_byte = if composing {
            caret
        } else if anchor <= head {
            byte_at(&before, anchor.saturating_sub(start))
        } else {
            caret + byte_at(&after, anchor.min(end) - head)
        };
        let mut context = plico::TextInputSnapshot::around(&before, &after, anchor_byte);
        self.composition
            .apply_selection(&mut context, selection, |index| text.utf16_offset(index));
        context.multiline = true;
        context.completion = true;
        context.spellcheck = true;
        Some(WidgetImeState {
            cursor_area,
            input: context,
        })
    }
}
