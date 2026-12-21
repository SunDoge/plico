use super::*;
use android_activity::{InputStatus, input::*};
impl<S: FrameSource> Host<S> {
    pub(super) fn input(&mut self) {
        let app = self.app.clone();
        let Ok(mut events) = app.input_events_iter() else {
            return;
        };
        while events.next(|event| {
            let handled = match event {
                InputEvent::MotionEvent(m) => self.motion(m),
                InputEvent::KeyEvent(k) => self.key(k),
                _ => false,
            };
            if handled {
                self.dirty = true;
                InputStatus::Handled
            } else {
                InputStatus::Unhandled
            }
        }) {}
    }
    pub(super) fn cancel(&mut self) {
        for (_, mut contact) in self.touches.drain() {
            contact.phase = PointerPhase::Cancel;
            contact.buttons = 0;
            contact.button = None;
            self.source.handle_event(UiEvent::Pointer(contact));
        }

        self.accent = None;
    }
    fn motion(&mut self, event: &MotionEvent<'_>) -> bool {
        let Some((_, window)) = &self.surface else {
            return false;
        };
        let phase = match event.action() {
            MotionAction::Down | MotionAction::PointerDown => PointerPhase::Down,
            MotionAction::Up | MotionAction::PointerUp => PointerPhase::Up,
            MotionAction::Move => PointerPhase::Move,
            MotionAction::Cancel => {
                self.cancel();
                return true;
            }
            _ => return false,
        };
        let scale = window.scale_factor();
        for (index, p) in event.pointers().enumerate() {
            if phase != PointerPhase::Move && index != event.pointer_index() {
                continue;
            }
            let id = PointerId {
                lo: p.pointer_id() as u32,
                hi: 1,
            };
            let primary = self
                .touches
                .get(&id)
                .map_or(self.touches.is_empty(), |e| e.properties.primary);
            let contact = PointerEvent {
                phase,
                position: Point {
                    x: p.x() as f64 / scale,
                    y: p.y() as f64 / scale,
                },
                button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
                buttons: u32::from(phase != PointerPhase::Up),
                modifiers: Modifiers::empty(),
                properties: PointerProperties {
                    id,
                    primary,
                    pointer_type: PointerType::Touch,
                    pressure: Some(p.pressure() as f64),
                    ..Default::default()
                },
            };
            if phase == PointerPhase::Up {
                self.touches.remove(&id);
            } else {
                self.touches.insert(id, contact);
            }
            self.source.handle_event(UiEvent::Pointer(contact));
        }
        true
    }
    fn key(&mut self, event: &KeyEvent<'_>) -> bool {
        let pressed = event.action() == KeyAction::Down;
        let code = event.key_code();
        if code == Keycode::Back {
            // OnBackInvokedDispatcher also receives hardware Back on API 33+.
            // The native key release must not pop a second destination.
            if !self.activity.owns_back && event.action() == KeyAction::Up {
                self.commit_back();
            }
            return true;
        }
        let meta = event.meta_state();
        let mut modifiers = Modifiers::empty();
        modifiers.set(Modifiers::CONTROL, meta.ctrl_on());
        modifiers.set(Modifiers::SHIFT, meta.shift_on());
        modifiers.set(Modifiers::ALT, meta.alt_on());
        modifiers.set(Modifiers::META, meta.meta_on());
        let shortcut = modifiers.primary_shortcut();
        let mut text = None;
        let logical = match code {
            Keycode::A if shortcut => "a",
            Keycode::C if shortcut => "c",
            Keycode::V if shortcut => "v",
            Keycode::X if shortcut => "x",
            Keycode::Enter | Keycode::NumpadEnter => "Enter",
            Keycode::Tab => "Tab",
            Keycode::Del => "Backspace",
            Keycode::ForwardDel => "Delete",
            Keycode::Escape => "Escape",
            Keycode::DpadUp => "ArrowUp",
            Keycode::DpadDown => "ArrowDown",
            Keycode::DpadLeft => "ArrowLeft",
            Keycode::DpadRight => "ArrowRight",
            Keycode::MoveHome => "Home",
            Keycode::MoveEnd => "End",
            Keycode::PageUp => "PageUp",
            Keycode::PageDown => "PageDown",
            _ => {
                let Ok(map) = self.app.device_key_character_map(event.device_id()) else {
                    return false;
                };
                match map.get(code, meta) {
                    Ok(KeyMapChar::Unicode(mut ch)) if !ch.is_control() => {
                        if pressed && let Some(accent) = self.accent.take() {
                            ch = map.get_dead_char(accent, ch).ok().flatten().unwrap_or(ch);
                        }
                        text = Some(ch.to_string());
                        if ch == ' ' {
                            "Space"
                        } else {
                            text.as_deref().unwrap()
                        }
                    }
                    Ok(KeyMapChar::CombiningAccent(ch)) => {
                        if pressed {
                            self.accent = Some(ch)
                        }
                        return true;
                    }
                    _ => return false,
                }
            }
        };
        let phase = if pressed {
            plico_renderer::KeyPhase::Down
        } else {
            plico_renderer::KeyPhase::Up
        };
        let mut key = plico_renderer::KeyEvent::logical(phase, logical, modifiers);
        key.repeat = event.repeat_count() > 0;
        let response = self.source.handle_event(UiEvent::Key(key));
        match response.clipboard {
            Some(plico_renderer::ClipboardRequest::Write(value)) => {
                let _ = clipboard::text(&self.app, Some(&value));
            }
            Some(plico_renderer::ClipboardRequest::WriteContent(content)) => {
                if let Some(text) = content.text.as_deref() {
                    let _ = clipboard::text(&self.app, Some(text));
                }
            }
            Some(
                request @ (plico_renderer::ClipboardRequest::Read
                | plico_renderer::ClipboardRequest::ReadIncludingEmpty),
            ) => {
                let value = clipboard::text(&self.app, None).ok().flatten();
                if value.is_some()
                    || request == plico_renderer::ClipboardRequest::ReadIncludingEmpty
                {
                    self.source
                        .handle_event(UiEvent::Paste(value.unwrap_or_default()));
                }
            }
            None => {}
        }
        if pressed
            && !shortcut
            && !response.consume_key_text
            && let Some(text) = text
        {
            self.source.handle_event(UiEvent::TextInput(text));
        }
        true
    }
}
