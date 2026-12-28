use super::*;

impl App {
    pub(super) fn observe_ime_event(&mut self, event: &UiEvent) {
        match event {
            UiEvent::Ime(ImeEvent::Preedit { text, .. } | ImeEvent::StyledPreedit { text, .. }) => {
                self.ime_composing = !text.is_empty();
            }
            UiEvent::Ime(
                ImeEvent::Commit(_) | ImeEvent::CommitWithSelection { .. } | ImeEvent::Disabled,
            ) => {
                self.ime_composing = false;
            }
            _ => {}
        }
    }

    pub(super) fn enable_ime_if_ready(&mut self) {
        if !self.ime_requested || self.ime_enabled {
            return;
        }
        let Some(shell) = self.state.as_ref() else {
            return;
        };
        // Enable composition immediately when focus enters an editor. Waiting
        // for a painted caret makes AppKit begin the first preedit against
        // stale geometry; the complete snapshot is published after layout.
        let capabilities = ImeCapabilities::new()
            .with_cursor_area()
            .with_hint_and_purpose()
            .with_surrounding_text();
        let data = self.ime_data(true);
        let request = ImeRequest::Enable(
            ImeEnableRequest::new(capabilities, data)
                .expect("IME capabilities and initial data must match"),
        );
        if shell.window().request_ime_update(request).is_ok() {
            self.ime_enabled = true;
            tracing::debug!(target: "plico::ime", "enabled IME for focused editor");
        }
    }

    pub(super) fn update_ime_state(&mut self) {
        let state = self.source.ime_state();
        // A declarative autofocus can establish a text client before any key or
        // pointer event has supplied EventResponse::text_input.
        if state.is_some() {
            self.ime_requested = true;
        } else if self.ime_state.is_some() {
            self.ime_requested = false;
            if self.ime_enabled
                && let Some(shell) = self.state.as_ref()
                && shell
                    .window()
                    .request_ime_update(ImeRequest::Disable)
                    .is_ok()
            {
                self.ime_enabled = false;
            }
        }
        let changed = state != self.ime_state;
        let restart = self.ime_enabled
            && self.ime_requested
            && ime_client_changed(self.ime_state.as_ref(), state.as_ref());
        self.ime_state = state;
        if restart && let Some(shell) = self.state.as_ref() {
            match shell.window().request_ime_update(ImeRequest::Disable) {
                Ok(()) => {
                    self.ime_enabled = false;
                    tracing::debug!(
                        target: "plico::ime",
                        "restarting IME after focused text client changed"
                    );
                }
                Err(error) => {
                    tracing::warn!(
                        target: "plico::ime",
                        %error,
                        "failed to reset IME after focused text client changed"
                    );
                }
            }
        }
        if self.ime_requested && !self.ime_enabled {
            self.enable_ime_if_ready();
        }
        if !changed || !self.ime_enabled {
            return;
        }
        if let Some(shell) = self.state.as_ref() {
            let data = self.ime_data(false);
            if shell
                .window()
                .request_ime_update(ImeRequest::Update(data))
                .is_ok()
            {
                let (position, size) =
                    ime_cursor_rect(self.ime_state.as_ref().map(|state| state.cursor_area));
                tracing::debug!(
                    target: "plico::ime",
                    x = position.x,
                    y = position.y,
                    width = size.width,
                    height = size.height,
                    "updated IME caret area"
                );
            }
        }
    }

    fn ime_data(&self, enabling: bool) -> ImeRequestData {
        let state = self.ime_state.as_ref();
        let (position, size) = ime_cursor_rect(state.map(|s| s.cursor_area));
        let (hint, purpose) = ime_hint_and_purpose(state);
        let data = ImeRequestData::default()
            .with_cursor_area(position.into(), size.into())
            .with_hint_and_purpose(hint, purpose);
        let surrounding = state.and_then(|state| {
            let input = &state.input;
            ImeSurroundingText::new(
                input.surrounding_text.clone(),
                input.surrounding_cursor,
                input.surrounding_anchor,
            )
            .ok()
        });
        match surrounding {
            Some(text) => data.with_surrounding_text(text),
            // Initial data must supply every advertised capability. During
            // updates an omitted surrounding context leaves it untouched.
            None if enabling => {
                data.with_surrounding_text(ImeSurroundingText::new(String::new(), 0, 0).unwrap())
            }
            None => data,
        }
    }
}
