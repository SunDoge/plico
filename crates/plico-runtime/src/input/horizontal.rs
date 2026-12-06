use super::Geometry;
use plico::TextBuffer;
use plico_renderer::paragraph::{VisualCaret, move_visual_selection};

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
        move_visual_selection(
            buffer,
            right,
            extend,
            |caret| self.layout.visual_rect(caret),
            |caret, right| self.layout.visual_step(caret, right),
        );
    }
}
