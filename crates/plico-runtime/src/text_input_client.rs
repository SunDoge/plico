use crate::Adapter;
use plico::{Engine, TextClientEdit, TextInputBinding};
use plico_renderer::{EventResponse, ImeEvent, ImeState, UiEvent};

pub(super) fn document_range(range: std::ops::Range<usize>) -> std::ops::Range<usize> {
    range.start.min(range.end)..range.start.max(range.end)
}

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
                .node(entity)
                .is_some_and(|node| !node.style.input_ime_disabled)
            && engine
                .text_input_client(entity)
                .is_none_or(|binding| binding.client.input_method_enabled())
    }

    fn focused_custom_input<'a>(&self, engine: &'a Engine) -> Option<&'a TextInputBinding> {
        let entity = self.focused?;
        self.modal_allows(engine, entity).then_some(())?;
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

    pub(super) fn ime_query_client<'a>(
        &self,
        engine: &'a Engine,
    ) -> Option<&'a dyn plico::TextInputClient> {
        let client = &self.focused_custom_input(engine)?.client;
        client.input_method_enabled().then_some(client.as_ref())
    }

    pub(super) fn ime_range_bounds(
        &self,
        engine: &Engine,
        range: std::ops::Range<usize>,
    ) -> Option<plico::ImeRangeResult<[f64; 4]>> {
        let result = self.ime_query_client(engine)?.ime_query_bounds(range)?;
        let local = result.value;
        if !local.iter().all(|v| v.is_finite()) || local[2] < local[0] || local[3] < local[1] {
            return None;
        }
        let id = self.backend_id(self.focused?)?;
        let [x, y, ..] = self.placed[*self.placed_indices.get(&id)?]
            .rect
            .map(f64::from);
        let bounds =
            self.visual_rect(id, [x + local[0], y + local[1], x + local[2], y + local[3]])?;
        Some(result.map(|_| bounds))
    }

    pub(super) fn ime_index_at(
        &self,
        engine: &Engine,
        point: plico_renderer::Point,
    ) -> Option<usize> {
        if !point.x.is_finite() || !point.y.is_finite() {
            return None;
        }
        let client = self.ime_query_client(engine)?;
        let id = self.backend_id(self.focused?)?;
        let layout = self.layout_point(id, point.x, point.y)?;
        let [x, y, ..] = self.placed[*self.placed_indices.get(&id)?]
            .rect
            .map(f64::from);
        client.ime_character_index_for_point([layout.x - x, layout.y - y])
    }

    pub(super) fn custom_input_ime_state(&self, engine: &Engine) -> Option<ImeState> {
        let binding = self.focused_custom_input(engine)?;
        if !binding.client.input_method_enabled() {
            return None;
        }
        let snapshot = binding.client.snapshot();
        let id = self.backend_id(self.focused?)?;
        let node = &self.placed[self.placed_indices[&id]];
        let caret = client_caret_rect(node.rect, binding, &snapshot).unwrap_or_else(|| {
            let [left, top, _, bottom] = node.rect.map(f64::from);
            [left, top, left + 1., bottom.max(top + 1.)]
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
        let binding = engine.text_input_client(entity)?;
        let id = self.backend_id(entity)?;
        let node = &self.placed[*self.placed_indices.get(&id)?];
        client_caret_rect(node.rect, binding, &binding.client.snapshot())
            .map(|rect| rect.map(|v| v as f32))
    }
}

fn client_caret_rect(
    frame: [f32; 4],
    binding: &TextInputBinding,
    snapshot: &plico::TextInputSnapshot,
) -> Option<[f64; 4]> {
    let head = if snapshot.selection_reversed {
        snapshot.selection.start
    } else {
        snapshot.selection.end
    };
    binding
        .client
        .ime_query_bounds(head..head)
        .and_then(|bounds| text_caret_rect(frame, Some(bounds.value)))
        .or_else(|| text_caret_rect(frame, snapshot.caret))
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
