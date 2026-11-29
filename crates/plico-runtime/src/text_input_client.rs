use crate::Adapter;
use plico::{Engine, TextClientEdit, TextInputBinding};
use plico_renderer::{EventResponse, ImeEvent, ImeState, UiEvent};

pub(super) struct ActiveTextInput(TextInputBinding);

impl Drop for ActiveTextInput {
    fn drop(&mut self) {
        if self.0.client.snapshot().marked_range.is_some() {
            self.0.client.edit(TextClientEdit::Unmark);
        }
    }
}

impl Adapter {
    pub(super) fn input_enables_ime(engine: &Engine, entity: plico::Entity) -> bool {
        Self::input_takes_text(engine, entity)
            && engine
                .text_input_client(entity)
                .is_none_or(|binding| binding.client.input_method_enabled())
    }

    fn focused_custom_input<'a>(&self, engine: &'a Engine) -> Option<&'a TextInputBinding> {
        let entity = self.focused?;
        Self::input_takes_text(engine, entity).then_some(())?;
        let id = self.backend_id(entity)?;
        self.placed_indices.contains_key(&id).then_some(())?;
        engine.text_input_client(entity)
    }

    pub(super) fn sync_custom_input_focus(&mut self, engine: &Engine) {
        let current = self
            .focused_custom_input(engine)
            .filter(|binding| binding.client.input_method_enabled());
        if self.active_custom_input.as_ref().map(|active| active.0.id)
            == current.map(|binding| binding.id)
        {
            return;
        }
        self.active_custom_input = current.cloned().map(ActiveTextInput);
    }

    pub(super) fn custom_input_event(
        &self,
        engine: &Engine,
        event: &mut UiEvent,
    ) -> Option<EventResponse> {
        let client = &self.focused_custom_input(engine)?.client;
        let ime_enabled = client.input_method_enabled();
        let edit = match event {
            UiEvent::Ime(_) if !ime_enabled => None,
            UiEvent::TextInput(text) | UiEvent::Ime(ImeEvent::Commit(text)) => {
                Some(TextClientEdit::Commit(std::mem::take(text)))
            }
            UiEvent::Paste(text) => Some(TextClientEdit::Paste(std::mem::take(text))),
            UiEvent::Ime(ImeEvent::Preedit { text, cursor }) => {
                let selection = cursor.and_then(|(start, end)| {
                    let start = text.get(..start)?.encode_utf16().count();
                    let end = text.get(..end)?.encode_utf16().count();
                    Some(start.min(end)..start.max(end))
                });
                Some(TextClientEdit::Preedit {
                    text: std::mem::take(text),
                    selection,
                })
            }
            UiEvent::Ime(ImeEvent::Disabled) => Some(TextClientEdit::Unmark),
            UiEvent::Ime(ImeEvent::Enabled) => None,
            UiEvent::Ime(ImeEvent::DeleteSurrounding {
                before_bytes,
                after_bytes,
            }) => Some(TextClientEdit::DeleteSurrounding {
                before_bytes: *before_bytes,
                after_bytes: *after_bytes,
            }),
            UiEvent::Key(key)
                if (ime_enabled
                    && !key.modifiers.control()
                    && !key.modifiers.meta()
                    && client.snapshot().marked_range.is_some())
                    || client.key(key) =>
            {
                None
            }
            _ => return None,
        };
        if let Some(edit) = edit {
            client.edit(edit);
        }
        Some(EventResponse {
            handled: true,
            request_redraw: true,
            consume_key_text: true,
            text_input: Some(ime_enabled),
            ..EventResponse::IGNORED
        })
    }

    pub(super) fn custom_input_ime_state(&self, engine: &Engine) -> Option<ImeState> {
        let binding = self.focused_custom_input(engine)?;
        if !binding.client.input_method_enabled() {
            return None;
        }
        let snapshot = binding.client.snapshot();
        let id = self.backend_id(self.focused?)?;
        let node = &self.placed[self.placed_indices[&id]];
        let caret = text_caret_rect(node.rect, snapshot.caret).unwrap_or_else(|| {
            let [left, top, ..] = node.rect.map(f64::from);
            [left, top, left + 1., top + 1.]
        });
        let cursor_area = self.visual_rect(id, caret)?;
        let valid = snapshot.surrounding.len() < 4000
            && snapshot
                .surrounding
                .is_char_boundary(snapshot.surrounding_cursor)
            && snapshot
                .surrounding
                .is_char_boundary(snapshot.surrounding_anchor);
        let (surrounding_text, surrounding_cursor, surrounding_anchor) = if valid {
            (
                snapshot.surrounding,
                snapshot.surrounding_cursor,
                snapshot.surrounding_anchor,
            )
        } else {
            (String::new(), 0, 0)
        };
        Some(ImeState {
            client_id: binding.id,
            cursor_area,
            surrounding_text,
            surrounding_cursor,
            surrounding_anchor,
            selection_utf16: snapshot.selection,
            selection_reversed: snapshot.selection_reversed,
            marked_range_utf16: snapshot.marked_range,
            purpose: plico_renderer::WidgetImePurpose::Normal,
            multiline: snapshot.multiline,
            completion: false,
            spellcheck: false,
        })
    }

    pub(super) fn custom_input_caret(
        &self,
        engine: &Engine,
        entity: plico::Entity,
    ) -> Option<[f32; 4]> {
        let caret = engine.text_input_client(entity)?.client.snapshot().caret;
        let id = self.backend_id(entity)?;
        let node = &self.placed[*self.placed_indices.get(&id)?];
        text_caret_rect(node.rect, caret).map(|rect| rect.map(|v| v as f32))
    }
}

fn text_caret_rect(frame: [f32; 4], caret: Option<[f64; 4]>) -> Option<[f64; 4]> {
    let [left, top, right, bottom] = caret?;
    if [left, top, right, bottom].iter().any(|v| !v.is_finite()) || right < left || bottom <= top {
        return None;
    }
    let x = f64::from(frame[0]);
    let y = f64::from(frame[1]);
    Some([x + left, y + top, x + right.max(left + 1.), y + bottom])
}
