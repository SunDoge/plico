//! Shared TextBuffer input, navigation, and semantic projection for the owned field.

use plico::{InputEdit, KeyEvent, StandardShortcut, TextBuffer};
use plico_renderer::{
    ClipboardRequest, ImeEvent, PointerButton, PointerEvent, PointerPhase,
    platform::accessibility::{SemanticText, SemanticTextRun, plain_text_runs},
};

use super::{InputNavigation, TextInputWidget};
use crate::{AccessCx, Color, EventCx, EventResult, style::resolve_color};

pub(super) fn new_buffer(value: &str, multiline: bool) -> TextBuffer {
    let buffer = if multiline {
        TextBuffer::multiline()
    } else {
        TextBuffer::new()
    };
    if !value.is_empty() {
        buffer.set(value.to_owned().into());
        buffer.edit(InputEdit::End(false));
    }
    buffer
}

impl TextInputWidget {
    pub(super) fn apply_edit(&mut self, edit: InputEdit) -> EventResult {
        let revision = self.buffer.value_revision();
        let was_composing = self.is_composing();
        self.buffer.edit_at(edit, self.now);
        self.edit_result(revision, was_composing)
    }

    fn edit_result(&mut self, previous_value_revision: u64, was_composing: bool) -> EventResult {
        let changed = self.buffer.value_revision() != previous_value_revision;
        self.pending_edit |= changed;
        EventResult {
            handled: true,
            request_rebuild: changed || was_composing != self.is_composing(),
            request_paint: true,
            consume_key_text: true,
            ..EventResult::IGNORED
        }
    }

    pub(super) fn ime_edit(&mut self, event: &ImeEvent) -> EventResult {
        match event {
            ImeEvent::Preedit { text, cursor } => {
                self.buffer.set_preedit(text.clone().into(), *cursor);
                EventResult {
                    request_paint: true,
                    ..EventResult::REBUILD
                }
            }
            ImeEvent::Commit(text) => {
                let revision = self.buffer.value_revision();
                let was_composing = self.is_composing();
                self.buffer
                    .commit_ime_text(text.clone().into(), 0, self.now);
                self.edit_result(revision, was_composing)
            }
            ImeEvent::Disabled => self.apply_edit(InputEdit::ClearPreedit),
            ImeEvent::DeleteSurrounding {
                before_bytes,
                after_bytes,
            } => self.apply_edit(InputEdit::DeleteSurrounding(*before_bytes, *after_bytes)),
            ImeEvent::Enabled => EventResult::HANDLED,
        }
    }

    pub(super) fn pointer_edit(
        &mut self,
        cx: &mut EventCx<'_>,
        event: &PointerEvent,
    ) -> EventResult {
        let extend = match event.phase {
            PointerPhase::Down if event.button == Some(PointerButton::Primary) => {
                cx.focus_self();
                self.dragging = true;
                event.modifiers.shift()
            }
            PointerPhase::Move if self.dragging && event.buttons & 1 != 0 => true,
            PointerPhase::Up | PointerPhase::Cancel if self.dragging => {
                self.dragging = false;
                return EventResult::HANDLED;
            }
            _ => return EventResult::IGNORED,
        };
        let rect = cx.rect();
        let hit = self
            .hit_layout
            .borrow()
            .as_ref()
            .filter(|layout| layout.revision == self.buffer.value_revision())
            .map_or_else(
                || self.buffer.with_value(str::len),
                |layout| layout.hit(event.position.x - rect.x0, event.position.y - rect.y0),
            );
        let revision = self.buffer.value_revision();
        let was_composing = self.is_composing();
        let position = self.buffer.confirm_pointer_preedit(hit, false, 0, self.now);
        self.buffer.edit(InputEdit::Select(position, extend));
        self.edit_result(revision, was_composing)
    }

    pub(super) fn key_edit(&mut self, event: &KeyEvent) -> EventResult {
        let key = event.key.as_str();
        let mods = event.modifiers;
        let shift = mods.shift();
        if self.is_composing() {
            return match key {
                "Escape" => self.apply_edit(InputEdit::ClearPreedit),
                "Enter" => EventResult::HANDLED,
                _ => EventResult::IGNORED,
            };
        }

        if event.matches_standard_shortcut(StandardShortcut::SelectAll) {
            return self.apply_edit(InputEdit::SelectAll);
        }
        if event.matches_standard_shortcut(StandardShortcut::Undo) {
            return self.apply_edit(InputEdit::Undo);
        }
        if event.matches_standard_shortcut(StandardShortcut::Redo) {
            return self.apply_edit(InputEdit::Redo);
        }
        if event.matches_standard_shortcut(StandardShortcut::Copy) {
            return self.clipboard_selection(false);
        }
        if event.matches_standard_shortcut(StandardShortcut::Cut) {
            return self.clipboard_selection(true);
        }
        if event.matches_standard_shortcut(StandardShortcut::Paste) {
            return EventResult {
                consume_key_text: true,
                clipboard: Some(ClipboardRequest::Read),
                ..EventResult::HANDLED
            };
        }

        if key == "Enter" && mods.is_empty() {
            if self.multiline {
                return self.apply_edit(InputEdit::Insert("\n".to_owned().into()));
            }
            self.pending_submit = true;
            return EventResult {
                consume_key_text: true,
                ..EventResult::REBUILD
            };
        }
        if self.navigation && mods.is_empty() {
            let nav = match key {
                "ArrowUp" => Some(InputNavigation::Previous),
                "ArrowDown" => Some(InputNavigation::Next),
                "PageUp" => Some(InputNavigation::PageUp),
                "PageDown" => Some(InputNavigation::PageDown),
                "Escape" => Some(InputNavigation::Cancel),
                "Backspace" if self.buffer.is_empty() => Some(InputNavigation::EmptyBackspace),
                _ => None,
            };
            if let Some(nav) = nav {
                self.pending_nav = Some(nav);
                return EventResult {
                    consume_key_text: true,
                    ..EventResult::REBUILD
                };
            }
        }
        let word = if cfg!(target_os = "macos") {
            mods.alt()
        } else {
            mods.control() && !mods.alt()
        };
        let line = cfg!(target_os = "macos") && mods.primary_shortcut();
        let edit = match key {
            "ArrowLeft" if line => InputEdit::Home(shift),
            "ArrowRight" if line => InputEdit::End(shift),
            "ArrowLeft" | "ArrowRight" if word => InputEdit::MoveWord {
                right: key == "ArrowRight",
                extend: shift,
            },
            "ArrowLeft" => InputEdit::Left(shift),
            "ArrowRight" => InputEdit::Right(shift),
            "Home" => InputEdit::Home(shift),
            "End" => InputEdit::End(shift),
            "Backspace" | "Delete" if word => InputEdit::DeleteWord {
                forward: key == "Delete",
            },
            "Backspace" => InputEdit::Backspace,
            "Delete" => InputEdit::Delete,
            _ if !mods.control()
                && !mods.meta()
                && !mods.alt()
                && event.text.is_none()
                && key.chars().count() == 1 =>
            {
                InputEdit::Type(key.to_owned().into())
            }
            _ => return EventResult::IGNORED,
        };
        self.apply_edit(edit)
    }

    fn clipboard_selection(&mut self, cut: bool) -> EventResult {
        let Some(value) = self
            .buffer
            .selected_text()
            .filter(|value| !value.is_empty())
        else {
            return EventResult {
                consume_key_text: true,
                ..EventResult::HANDLED
            };
        };
        let mut result = if cut {
            self.apply_edit(InputEdit::Delete)
        } else {
            EventResult::HANDLED
        };
        result.consume_key_text = true;
        result.clipboard = Some(ClipboardRequest::Write(value));
        result
    }

    pub(super) fn accessible_document(&self, cx: &AccessCx<'_>) -> Option<SemanticText> {
        let (value, revision, selection) = self.buffer.accessible_text_snapshot()?;
        let color = resolve_color(cx.theme, Color::Foreground).to_rgba8();
        let template = SemanticTextRun {
            font_size: self.font_size,
            font_weight: 400,
            foreground: [color.r, color.g, color.b, color.a],
            ..Default::default()
        };
        Some(SemanticText {
            revision: SemanticText::INPUT_REVISION | revision,
            selection,
            runs: plain_text_runs(&value, template).into(),
            origin: [cx.rect.x0 as f32, cx.rect.y0 as f32],
            scale: 1.,
            custom_links: false,
            visible: Vec::new(),
        })
    }
}
