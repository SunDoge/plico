//! The platform sends UTF-8 byte offsets. Code uses bytes and rich text uses
//! Unicode scalar indices, but both report the marked selection in UTF-16.
use plico::TextInputSnapshot;
use plico_renderer::{ImeEvent, preedit::PreeditStyle};
use std::ops::Range;

#[derive(Default)]
pub(crate) struct Composition {
    pub text: String,
    pub cursor: usize,
    selection_utf16: [usize; 2],
    length_utf16: usize,
    decorations: Vec<(Range<usize>, PreeditStyle)>,
}

impl Composition {
    /// Called only for a preedit, before the editor handles commits or selection changes.
    pub fn update(&mut self, event: &ImeEvent, index: fn(&str) -> usize) {
        let (ImeEvent::Preedit { text, cursor } | ImeEvent::StyledPreedit { text, cursor, .. }) =
            event
        else {
            return;
        };
        let (anchor, head) = cursor.unwrap_or((text.len(), text.len()));
        let prefix = |byte| &text[..text.floor_char_boundary(byte)];
        self.cursor = index(prefix(head));
        self.selection_utf16 = [anchor, head].map(|byte| prefix(byte).encode_utf16().count());
        self.length_utf16 = text.encode_utf16().count();
        self.text.clone_from(text);
        self.decorations.clear();
        self.decorations.extend(event.preedit_spans().map(|span| {
            (
                index(prefix(span.range.start))..index(prefix(span.range.end)),
                span.style,
            )
        }));
    }

    pub fn decorate(
        &self,
        marked: &Range<usize>,
        mut paint: impl FnMut(Range<usize>, PreeditStyle),
    ) {
        if self.decorations.is_empty() {
            paint(marked.clone(), PreeditStyle::Default);
        } else {
            for (range, style) in &self.decorations {
                paint(marked.start + range.start..marked.start + range.end, *style);
            }
        }
    }

    pub fn apply_selection(
        &self,
        context: &mut TextInputSnapshot,
        [anchor, head]: [usize; 2],
        utf16: impl Fn(usize) -> usize,
    ) {
        let [a, h] = if self.text.is_empty() {
            context.marked_range_utf16 = None;
            [utf16(anchor), utf16(head)]
        } else {
            let start = utf16(anchor.min(head));
            context.marked_range_utf16 = Some(start..start + self.length_utf16);
            self.selection_utf16.map(|units| start + units)
        };
        context.selection_utf16 = a.min(h)..a.max(h);
        context.selection_reversed = h < a;
    }
}

#[test]
fn editors_agree_on_marked_selection_but_use_their_own_layout_units() {
    use plico_renderer::preedit::PreeditSpan;
    let span = |range| PreeditSpan {
        range,
        style: PreeditStyle::Active,
    };
    let input = ImeEvent::StyledPreedit {
        text: "😀拼".into(),
        cursor: Some((usize::MAX, 5)),
        spans: vec![span(1..4), span(4..7), span(7..7)],
    };
    let mut composition = Composition::default();
    for (index, pos, range) in [
        (str::len as fn(&str) -> usize, 4, 4..7),
        (|s| s.chars().count(), 1, 1..2),
    ] {
        composition.update(&input, index);
        assert_eq!(composition.cursor, pos);
        assert_eq!(composition.decorations, [(range, PreeditStyle::Active)]);
        let mut context = TextInputSnapshot::default();
        composition.apply_selection(&mut context, [9, 3], |i| i);
        assert!(context.selection_reversed);
        assert_eq!(context.selection_utf16, 5..6);
        assert_eq!(context.marked_range_utf16, Some(3..6));
    }
}
