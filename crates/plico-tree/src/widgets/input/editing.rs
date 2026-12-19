//! Shared TextBuffer input, navigation, and semantic projection for the owned field.

use plico::{InputEdit, KeyEvent, StandardShortcut, TextBuffer};
use plico_renderer::{
    ClipboardRequest, ImeEvent, PointerButton, PointerEvent, PointerPhase,
    paragraph::{VisualCaret, move_visual_selection},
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

#[derive(Clone, Copy)]
pub(super) enum DragSelection {
    Caret,
    Word((usize, usize)),
    Paragraph((usize, usize)),
}

impl TextInputWidget {
    pub(super) fn apply_edit(&mut self, edit: InputEdit) -> EventResult {
        if let Some(code) = self.code {
            match &edit {
                InputEdit::Insert(text) | InputEdit::Type(text) => {
                    return self.code_insert(code, text, false);
                }
                InputEdit::ReplaceAll(text) => return self.code_insert(code, text, true),
                _ => {}
            }
        }
        self.preferred_x = None;
        let revision = self.buffer.value_revision();
        let was_composing = self.is_composing();
        self.buffer.edit_at(edit, self.now);
        self.edit_result(revision, was_composing)
    }

    pub(super) fn edit_result(
        &mut self,
        previous_value_revision: u64,
        was_composing: bool,
    ) -> EventResult {
        let changed = self.buffer.value_revision() != previous_value_revision;
        self.pending_edit |= changed;
        EventResult {
            handled: true,
            request_rebuild: self.code.is_some() || changed || was_composing != self.is_composing(),
            request_paint: true,
            consume_key_text: true,
            ..EventResult::IGNORED
        }
    }

    pub(super) fn ime_edit(&mut self, event: &ImeEvent) -> EventResult {
        match event {
            ImeEvent::SelectRange(range) => {
                if self.buffer.is_secret() {
                    return EventResult::IGNORED;
                }
                let (a, b) = super::rendering::utf16_bytes(&self.value, range);
                self.apply_edit(InputEdit::SelectRange(a, b))
            }
            ImeEvent::Preedit { text, cursor } | ImeEvent::StyledPreedit { text, cursor, .. } => {
                self.preedit_spans.clear();
                if let ImeEvent::StyledPreedit { spans, .. } = event {
                    self.preedit_spans
                        .extend(spans.iter().filter(|span| span.valid_for(text)).cloned());
                }
                self.buffer.set_preedit(text.clone().into(), *cursor);
                EventResult {
                    request_paint: true,
                    ..EventResult::REBUILD
                }
            }
            ImeEvent::Commit(text) | ImeEvent::CommitWithSelection { text, .. } => {
                if let Some(code) = self.code {
                    return self.code_insert(code, text, false);
                }
                let revision = self.buffer.value_revision();
                let was_composing = self.is_composing();
                if let ImeEvent::CommitWithSelection { selection, .. } = event {
                    self.buffer
                        .commit_ime_text_with_selection(text, *selection, 0);
                } else {
                    self.buffer
                        .commit_ime_text(text.clone().into(), 0, self.now);
                }
                self.edit_result(revision, was_composing)
            }
            ImeEvent::Disabled => self.apply_edit(InputEdit::ClearPreedit),
            ImeEvent::DeleteSurrounding {
                before_bytes,
                after_bytes,
            } => self.apply_edit(InputEdit::DeleteSurrounding(*before_bytes, *after_bytes)),
            ImeEvent::DeleteRange { offset, length } => {
                let revision = self.buffer.value_revision();
                let was_composing = self.is_composing();
                self.buffer.delete_ime_range(*offset, *length);
                self.preferred_x = None;
                self.edit_result(revision, was_composing)
            }
            ImeEvent::Enabled => EventResult::HANDLED,
        }
    }

    pub(super) fn pointer_edit(
        &mut self,
        cx: &mut EventCx<'_>,
        event: &PointerEvent,
    ) -> EventResult {
        let middle =
            event.phase == PointerPhase::Down && event.button == Some(PointerButton::Auxiliary);
        let down = middle
            || event.phase == PointerPhase::Down && event.button == Some(PointerButton::Primary);
        if down {
            if !middle {
                cx.focus_self();
            }
        } else {
            match event.phase {
                PointerPhase::Move if self.drag_selection.is_some() && event.buttons & 1 != 0 => {}
                PointerPhase::Up | PointerPhase::Cancel if self.drag_selection.take().is_some() => {
                    return EventResult::HANDLED;
                }
                _ => return EventResult::IGNORED,
            }
        }
        let rect = cx.rect();
        if let Some(code) = self.code {
            let index = code.index((event.position.x - rect.x0) as f32, rect.width() as f32);
            if middle {
                cx.focus_self();
            }
            self.drag_selection = (!middle).then_some(DragSelection::Caret);
            return self.apply_edit(InputEdit::Select(
                index.min(self.buffer.with_value(str::len)),
                !down || event.modifiers.shift(),
            ));
        }
        let hit = self
            .hit_layout
            .borrow()
            .as_ref()
            .filter(|layout| layout.revision == self.buffer.value_revision())
            .map(|layout| layout.hit(event.position.x - rect.x0, event.position.y - rect.y0));
        if middle {
            let Some(hit) = hit else {
                return EventResult::IGNORED;
            };
            cx.focus_self();
            self.drag_selection = None;
            let select = if self.buffer.is_secret() && self.password_visible {
                InputEdit::SelectValue
            } else {
                InputEdit::Select
            };
            return self.apply_edit(select(hit.byte, false));
        }
        let hit = hit.unwrap_or_else(|| VisualCaret {
            byte: if self.buffer.is_secret() {
                usize::MAX
            } else {
                self.buffer.with_value(str::len)
            },
            upstream: false,
        });
        let revision = self.buffer.value_revision();
        let was_composing = self.is_composing();
        if self.buffer.is_secret() {
            let position = if down {
                self.buffer
                    .confirm_pointer_preedit(hit.byte, self.password_visible, 0, self.now)
            } else {
                hit.byte
            };
            let extend = !down || event.modifiers.shift();
            let select = if self.password_visible {
                InputEdit::SelectValue
            } else {
                InputEdit::Select
            };
            self.buffer.edit(select(position, extend));
            self.drag_selection = Some(DragSelection::Caret);
            return self.edit_result(revision, was_composing);
        }
        let position = if down {
            self.buffer
                .confirm_pointer_preedit(hit.byte, false, 0, self.now)
        } else {
            hit.byte
        };
        if down {
            self.preferred_x = None;
            self.select_pointer_start(cx, event, position);
            if !was_composing
                && !event.modifiers.shift()
                && matches!(self.drag_selection, Some(DragSelection::Caret))
            {
                self.buffer
                    .select_visual(position, position, [hit.upstream; 2], Vec::new());
            }
        } else if let Some(selection) = self.drag_selection {
            let edit = match selection {
                DragSelection::Caret => InputEdit::Select(position, true),
                DragSelection::Word(range) => InputEdit::SelectWord {
                    at: position,
                    extend_from: Some(range),
                },
                DragSelection::Paragraph(range) => InputEdit::SelectParagraph {
                    at: position,
                    extend_from: Some(range),
                },
            };
            self.buffer.edit(edit);
        }
        let mut result = self.edit_result(revision, was_composing);
        if down && self.suggestion_popup.is_some() {
            self.pending_press = true;
            result.request_rebuild = true;
        }
        result
    }

    fn select_pointer_start(&mut self, cx: &EventCx<'_>, event: &PointerEvent, position: usize) {
        let count = self.clicks.press(event, self.now, cx.multi_click_settings);
        let selection_range = |buffer: &TextBuffer| {
            let (head, anchor) = buffer.selection_bytes();
            (head.min(anchor), head.max(anchor))
        };
        self.drag_selection = Some(match count {
            2 if !event.modifiers.shift() => {
                self.buffer.edit(InputEdit::SelectWord {
                    at: position,
                    extend_from: None,
                });
                DragSelection::Word(selection_range(&self.buffer))
            }
            3 if !event.modifiers.shift() => {
                self.buffer.edit(InputEdit::SelectParagraph {
                    at: position,
                    extend_from: None,
                });
                DragSelection::Paragraph(selection_range(&self.buffer))
            }
            _ => {
                self.buffer
                    .edit(InputEdit::Select(position, event.modifiers.shift()));
                DragSelection::Caret
            }
        });
    }

    pub(super) fn key_edit(&mut self, event: &KeyEvent, viewport_height: f32) -> EventResult {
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

        if let Some(code) = self.code
            && mods.is_empty()
            && matches!(key, "ArrowLeft" | "ArrowRight")
        {
            let (head, anchor) = self.buffer.selection_bytes();
            let at = head.min(code.length - 1);
            let next = match (head == anchor, key == "ArrowLeft") {
                (false, true) => head.min(anchor),
                (false, false) => head.max(anchor),
                (true, true) => at.saturating_sub(1),
                (true, false) => (at + 1).min(self.buffer.with_value(str::len)),
            };
            return self.apply_edit(InputEdit::Select(next, false));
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

        if self.find_navigation && key == "Enter" && mods == plico::Modifiers::SHIFT {
            return self.navigate_find(true);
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
        if self.multiline
            && (mods.is_empty() || mods == plico::Modifiers::SHIFT)
            && matches!(key, "ArrowUp" | "ArrowDown" | "PageUp" | "PageDown")
            && let Some((edit, x)) = self.hit_layout.borrow().as_ref().and_then(|layout| {
                let goal = self
                    .vertical_goal
                    .filter(|(revision, _)| *revision == self.buffer.revision())
                    .map(|(_, x)| x);
                layout.vertical_edit(&self.buffer, goal, key, shift, viewport_height)
            })
        {
            self.buffer.edit(edit);
            self.vertical_goal = Some((self.buffer.revision(), x));
            return EventResult {
                request_paint: true,
                consume_key_text: true,
                ..EventResult::HANDLED
            };
        }
        let word = if cfg!(target_os = "macos") {
            mods.alt()
        } else {
            mods.control() && !mods.alt()
        };
        let line = cfg!(target_os = "macos") && mods.primary_shortcut();
        let edit = match key {
            "ArrowUp" | "ArrowDown" | "PageUp" | "PageDown"
                if self.multiline && !mods.control() && !mods.alt() && !mods.meta() =>
            {
                let hit_guard = self.hit_layout.borrow();
                if let Some(hit) = hit_guard
                    .as_ref()
                    .filter(|layout| layout.revision == self.buffer.value_revision())
                {
                    let (head, _anchor) = self.buffer.selection_bytes();
                    let upstream = self
                        .buffer
                        .visual_selection()
                        .is_some_and(|(_, aff)| aff[0]);
                    let caret = VisualCaret {
                        byte: head,
                        upstream,
                    };
                    if let Some([x0, y0, _, y1]) = hit.carets().caret_rect(caret) {
                        let x = *self.preferred_x.get_or_insert(x0);
                        let line_h = (y1 - y0).max(self.font_size * 1.2);
                        let page_h = match self.style.height {
                            crate::Length::Px(h) if h > line_h => h - line_h,
                            _ => line_h * 4.,
                        };
                        let step = match key {
                            "ArrowUp" => -line_h,
                            "ArrowDown" => line_h,
                            "PageUp" => -page_h,
                            "PageDown" => page_h,
                            _ => 0.,
                        };
                        let target_y = (y0 + y1) * 0.5 + step;
                        let total_h = hit.height();
                        let next_byte = if target_y < 0. {
                            0
                        } else if target_y >= total_h {
                            self.value.len()
                        } else {
                            hit.hit_local(x, target_y).byte
                        };
                        drop(hit_guard);
                        self.buffer.edit(InputEdit::Select(next_byte, shift));
                        return EventResult {
                            request_paint: true,
                            consume_key_text: true,
                            ..EventResult::HANDLED
                        };
                    }
                }
                return EventResult::IGNORED;
            }
            "ArrowLeft" if line => InputEdit::Home(shift),
            "ArrowRight" if line => InputEdit::End(shift),
            "ArrowLeft" | "ArrowRight" if word => InputEdit::MoveWord {
                right: key == "ArrowRight",
                extend: shift,
            },
            "ArrowLeft" | "ArrowRight" => {
                self.preferred_x = None;
                let right = key == "ArrowRight";
                if !self.buffer.is_secret()
                    && let Some(hit) = self
                        .hit_layout
                        .borrow()
                        .as_ref()
                        .filter(|layout| layout.revision == self.buffer.value_revision())
                {
                    let carets = hit.carets();
                    move_visual_selection(
                        &self.buffer,
                        right,
                        shift,
                        |caret| carets.caret_rect(caret),
                        |caret, right| carets.step(caret, right),
                    );
                    return EventResult {
                        request_paint: true,
                        consume_key_text: true,
                        ..EventResult::HANDLED
                    };
                }
                if right {
                    InputEdit::Right(shift)
                } else {
                    InputEdit::Left(shift)
                }
            }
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

    pub(super) fn clipboard_selection(&mut self, cut: bool) -> EventResult {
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
        let runs = plain_text_runs(&value, template.clone());
        let visible = self
            .hit_layout
            .borrow_mut()
            .as_mut()
            .filter(|hit| hit.revision == self.buffer.value_revision())
            .map_or_else(Vec::new, |hit| hit.semantic_runs(&value, &runs, &template));
        Some(SemanticText {
            revision: SemanticText::INPUT_REVISION | revision,
            selection,
            runs: runs.into(),
            origin: [cx.rect.x0 as f32, cx.rect.y0 as f32],
            scale: 1.,
            custom_links: false,
            visible,
        })
    }
}
