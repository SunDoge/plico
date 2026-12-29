use plico::{ContextMenuItem, InputEdit, TextEditMenuLabels};
use plico_renderer::ClipboardRequest;

use super::{InputNavigation, TextInputWidget};
use crate::EventResult;

impl crate::widget::TextEditClient for TextInputWidget {
    fn allows_primary_selection(&self) -> bool {
        !self.buffer.is_secret() && self.code.is_none() && !self.is_composing()
    }

    fn handles_find_shortcut(&self) -> bool {
        self.find_navigation && !self.style.disabled
    }

    fn navigate_find(&mut self, previous: bool) -> EventResult {
        self.pending.navigation = Some(if previous {
            InputNavigation::Previous
        } else {
            InputNavigation::Next
        });
        EventResult::REBUILD.consuming_key_text()
    }

    fn menu_revision(&self) -> Option<u64> {
        (!self.style.disabled && !self.is_composing()).then(|| self.buffer.revision())
    }

    fn menu_items(&self) -> Vec<ContextMenuItem> {
        self.localizer
            .as_deref()
            .map_or_else(TextEditMenuLabels::default, TextEditMenuLabels::localized)
            .items(
                false,
                self.buffer.is_secret(),
                self.buffer.has_selection(),
                self.buffer.can_undo(),
                !self.buffer.is_empty(),
            )
    }

    fn menu_anchor(&self) -> [f32; 2] {
        self.buffer.caret_box().map_or(
            [
                self.style.padding.left,
                self.style.padding.top + self.font_size,
            ],
            |[x, _, _, y]| [x, y],
        )
    }

    fn prepare_pointer_menu(&mut self, position: kurbo::Vec2) {
        let hit = self
            .hit_layout
            .borrow()
            .as_ref()
            .filter(|layout| layout.revision == self.buffer.value_revision())
            .map(|layout| layout.hit(position.x, position.y));
        if self.is_composing() {
            self.buffer.edit(InputEdit::ClearPreedit);
            return;
        }
        if let Some(hit) = hit
            && !self.buffer.selection_contains(hit.byte, false)
        {
            self.buffer
                .select_visual(hit.byte, hit.byte, [hit.upstream; 2], Vec::new());
        }
    }

    fn apply_menu_command(&mut self, command: &str) -> EventResult {
        match command {
            "undo" => self.apply_edit(InputEdit::Undo),
            "cut" => self.clipboard_selection(true),
            "copy" => self.clipboard_selection(false),
            "paste" => EventResult {
                clipboard: Some(ClipboardRequest::Read),
                ..EventResult::HANDLED
            },
            "delete" if self.buffer.has_selection() => self.apply_edit(InputEdit::Delete),
            "selectAll" => self.apply_edit(InputEdit::SelectAll),
            _ => EventResult::IGNORED,
        }
    }

    fn paste_from_menu(&mut self, text: String) -> EventResult {
        self.apply_edit(InputEdit::Insert(text.into()))
    }
}
