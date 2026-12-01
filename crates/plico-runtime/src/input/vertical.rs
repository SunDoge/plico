//! Preferred inline caret position as in MyGO ui/editor_navigation.go, revision
//! 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc (licenses/MyGo-MIT.txt).
use super::Geometry;
use plico::{InputEdit, TextBuffer};

#[derive(Clone, Copy)]
pub(super) struct DesiredX {
    revision: u64,
    x: f32,
}

impl Geometry {
    pub(super) fn move_vertical(
        &mut self,
        buffer: &TextBuffer,
        head: usize,
        key: &str,
        extend: bool,
    ) {
        let Some([caret_x, top, _, bottom]) = self.layout.caret_rect(head) else {
            return;
        };
        // The buffer revision changes on horizontal movement, pointer selection,
        // IME or external edits, even when they land at exactly the same index.
        let x = self
            .desired_x
            .filter(|goal| goal.revision == buffer.revision())
            .map_or(caret_x, |goal| goal.x);
        let height = (bottom - top).max(1.);
        let lines = if matches!(key, "PageUp" | "PageDown") {
            ((self.key.size[1] / height).floor() - 1.).max(1.)
        } else {
            1.
        };
        let down = matches!(key, "ArrowDown" | "PageDown");
        let y = (top + bottom) * 0.5
            + if down {
                lines * height
            } else {
                -lines * height
            };
        let edit = if y < 0. {
            InputEdit::Home(extend)
        } else if y > self.layout.metrics().height {
            InputEdit::End(extend)
        } else {
            InputEdit::Select(self.layout.hit_test(x, y), extend)
        };
        buffer.edit(edit);
        self.desired_x = Some(DesiredX {
            revision: buffer.revision(),
            x,
        });
    }
}
