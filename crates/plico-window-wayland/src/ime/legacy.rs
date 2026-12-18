//! Weston implements text-input-v1. Keep its activation and batching rules
//! behind the same editor-session boundary as text-input-v3.
use super::*;
use plico::ImeCommitSelection;
use plico_renderer::preedit::{PreeditSpan, PreeditStyle};
use plico_renderer::{KeyEvent, KeyPhase, Modifiers};
use smithay_client_toolkit::seat::keyboard::Keysym;
use wayland_client::{WEnum, protocol::wl_surface::WlSurface};
use wayland_protocols::wp::text_input::zv1::client::{
    zwp_text_input_manager_v1::ZwpTextInputManagerV1 as Manager,
    zwp_text_input_v1::{
        ContentHint as Hint, ContentPurpose as Kind, Event, PreeditStyle as Style,
        ZwpTextInputV1 as Input,
    },
};

wayland_client::delegate_noop!(State: Manager);

#[derive(Default)]
pub(super) struct Legacy {
    manager: Option<Manager>,
    input: Option<Input>,
    surface: Option<WlSurface>,
    awaiting_enter: bool,
    edits: Edits,
    modifiers: Vec<Modifiers>,
    absolute_backspace: bool,
}

#[derive(Default)]
struct Edits {
    preedit_cursor: Option<i32>,
    spans: Vec<PreeditSpan>,
    delete: Option<(i32, u32)>,
    selection: Option<ImeCommitSelection>,
}

impl Edits {
    fn style(&mut self, index: u32, length: u32, style: WEnum<Style>) {
        let WEnum::Value(style) = style else { return };
        let Some(end) = index.checked_add(length) else {
            return;
        };
        let style = match style {
            Style::Default => PreeditStyle::Default,
            Style::None => PreeditStyle::None,
            Style::Active => PreeditStyle::Active,
            Style::Inactive => PreeditStyle::Inactive,
            Style::Highlight => PreeditStyle::Highlight,
            Style::Underline => PreeditStyle::Underline,
            Style::Selection => PreeditStyle::Selection,
            Style::Incorrect => PreeditStyle::Incorrect,
            _ => return,
        };
        self.spans.push(PreeditSpan {
            range: index as usize..end as usize,
            style,
        });
    }

    fn preedit(&mut self, text: String) -> ImeEvent {
        let cursor = self
            .preedit_cursor
            .take()
            .and_then(|index| usize::try_from(index).ok())
            .filter(|&index| text.is_char_boundary(index))
            .map(|index| (index, index));
        let mut spans = std::mem::take(&mut self.spans);
        spans.retain(|span| span.valid_for(&text));
        if spans.is_empty() {
            ImeEvent::Preedit { text, cursor }
        } else {
            ImeEvent::StyledPreedit {
                text,
                cursor,
                spans,
            }
        }
    }

    fn commit(self, text: String) -> Option<ImeEvent> {
        if let Some(selection) = self
            .selection
            .filter(|selection| text.is_empty() || selection.anchor != 0 || selection.caret != 0)
        {
            Some(ImeEvent::CommitWithSelection { text, selection })
        } else if !text.is_empty() || self.delete.is_none_or(|(_, length)| length == 0) {
            Some(ImeEvent::Commit(text))
        } else {
            None
        }
    }
}

impl Legacy {
    pub(super) fn bind(globals: &GlobalList, queue: &QueueHandle<State>) -> Self {
        Self {
            manager: globals.bind(queue, 1..=1, ()).ok(),
            ..Default::default()
        }
    }
    pub(super) fn attach(&mut self, queue: &QueueHandle<State>) {
        // There is no destructor request in v1. Reuse the object when a
        // keyboard capability disappears and later returns on the same seat.
        if self.input.is_none()
            && let Some(manager) = &self.manager
        {
            self.input = Some(manager.create_text_input(queue, ()));
        }
    }
}

impl Ime {
    pub(crate) fn legacy_input(&self) -> bool {
        self.legacy.input.is_some()
    }

    pub(crate) fn deactivate_legacy(&mut self, seat: &WlSeat, events: &mut dyn Sink) {
        if let Some(input) = &self.legacy.input
            && self.legacy.surface.take().is_some()
        {
            input.hide_input_panel();
            input.deactivate(seat);
            self.legacy.awaiting_enter = false;
            self.legacy.edits = Edits::default();
            self.leave(events);
        }
    }

    pub(crate) fn sync_legacy(
        &mut self,
        next: Option<ImeState>,
        seat: &WlSeat,
        surface: &WlSurface,
        events: &mut dyn Sink,
    ) -> bool {
        let Some(editor) = next else {
            self.deactivate_legacy(seat, events);
            return false;
        };
        let Some(input) = &self.legacy.input else {
            return false;
        };
        let activated = self.legacy.surface.is_none();
        if activated {
            self.legacy.surface = Some(surface.clone());
            self.legacy.awaiting_enter = true;
            input.activate(seat, surface);
        }
        if self.last.as_ref() == Some(&editor) {
            return true;
        }
        let switching = self
            .last
            .as_ref()
            .is_none_or(|last| last.client_id != editor.client_id);
        self.serial = self.serial.wrapping_add(1);
        if switching {
            if let Some(previous) = &self.last {
                events.disable_ime(previous.client_id);
                input.reset();
            }
            self.legacy.edits = Edits::default();
        }
        let (mut hint, purpose) = content_v1(editor.purpose);
        if editor.multiline {
            hint |= Hint::Multiline;
        }
        // v1 state is sticky across activation, so overwrite the context
        // with empty text when entering sensitive fields.
        let (text, cursor, anchor) = if hint.contains(Hint::SensitiveData) {
            ("", 0, 0)
        } else {
            if editor.completion {
                hint |= Hint::AutoCompletion;
            }
            if editor.spellcheck {
                hint |= Hint::AutoCorrection;
            }
            surrounding(
                &editor.surrounding_text,
                editor.surrounding_cursor,
                editor.surrounding_anchor,
            )
        };
        input.set_surrounding_text(text.to_owned(), cursor as u32, anchor as u32);
        input.set_content_type(hint, purpose);
        let [x, y, right, bottom] = editor.cursor_area;
        input.set_cursor_rectangle(
            x.floor() as i32,
            y.floor() as i32,
            (right - x).ceil().max(1.) as i32,
            (bottom - y).ceil().max(1.) as i32,
        );
        input.commit_state(self.serial);
        if activated {
            input.show_input_panel();
        }
        if switching {
            self.begin_session(self.serial, events);
        }
        self.last = Some(editor);
        true
    }
}

fn content_v1(purpose: Purpose) -> (Hint, Kind) {
    let secret = Hint::SensitiveData;
    let kind = match purpose {
        Purpose::Normal => Kind::Normal,
        Purpose::Password => return (secret | Hint::HiddenText, Kind::Password),
        Purpose::Pin => return (secret | Hint::HiddenText, Kind::Digits),
        Purpose::OneTimeCode { numeric } => {
            return (secret, if numeric { Kind::Digits } else { Kind::Normal });
        }
        Purpose::Terminal => Kind::Terminal,
        Purpose::Number => Kind::Number,
        Purpose::Phone => Kind::Phone,
        Purpose::Url => Kind::Url,
        Purpose::Email => Kind::Email,
        Purpose::Date => Kind::Date,
        Purpose::Time => Kind::Time,
        Purpose::DateTime => Kind::Datetime,
    };
    (Hint::empty(), kind)
}

fn surrounding_delete(
    editor: &ImeState,
    index: i32,
    length: u32,
    absolute_backspace: &mut bool,
) -> Option<(isize, usize)> {
    if length == 0 || content_v1(editor.purpose).0.contains(Hint::SensitiveData) {
        return None;
    }
    let (text, caret, _) = surrounding(
        &editor.surrounding_text,
        editor.surrounding_cursor,
        editor.surrounding_anchor,
    );
    let caret = i64::from(caret);
    let index = i64::from(index);
    let length = i64::from(length);
    let at_boundary = |offset| {
        usize::try_from(offset)
            .ok()
            .is_some_and(|offset| text.is_char_boundary(offset))
    };
    let start = caret + index;
    let end = start + length;
    let relative = at_boundary(start) && at_boundary(end);
    // Weston 14 sends an absolute context offset for Backspace. Once an
    // unambiguous request identifies it, keep that convention for this input.
    if index + length == caret && at_boundary(index) && (!relative || *absolute_backspace) {
        *absolute_backspace = true;
        Some((-(length as isize), length as usize))
    } else if relative {
        Some((index as isize, length as usize))
    } else {
        None
    }
}

fn panel_navigation_key(sym: Keysym, modifiers: u32) -> bool {
    modifiers == 0
        && matches!(
            sym,
            Keysym::Tab | Keysym::Return | Keysym::Left | Keysym::Right | Keysym::Up | Keysym::Down
        )
}

impl Dispatch<Input, ()> for State {
    fn event(
        state: &mut Self,
        input: &Input,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(device) = state
            .devices
            .iter_mut()
            .find(|d| d.ime.legacy.input.as_ref() == Some(input))
        else {
            return;
        };
        let ime = &mut device.ime;
        if let Event::ModifiersMap { map } = event {
            ime.legacy.modifiers = map
                .split(|&byte| byte == 0)
                .take(32)
                .map(|name| match name {
                    b"Shift" => Modifiers::SHIFT,
                    b"Control" => Modifiers::CONTROL,
                    b"Mod1" => Modifiers::ALT,
                    b"Mod4" => Modifiers::META,
                    _ => Modifiers::empty(),
                })
                .collect();
            return;
        }
        let Some(window) = device
            .ime_target
            .and_then(|key| state.windows.get_mut(&key))
        else {
            return;
        };
        let mut events = window.input_from(device.id);
        match event {
            Event::Enter { surface } => {
                if ime.legacy.surface.as_ref() == Some(&surface) {
                    ime.legacy.awaiting_enter = false;
                    ime.entered = true;
                }
            }
            Event::Leave => {
                ime.entered = false;
                ime.legacy.edits = Edits::default();
                if !ime.legacy.awaiting_enter {
                    ime.legacy.surface = None;
                    device.ime_target = None;
                    ime.leave(&mut events);
                }
            }
            _ if !ime.entered || ime.last.is_none() => {}
            Event::PreeditCursor { index } => ime.legacy.edits.preedit_cursor = Some(index),
            Event::PreeditStyling {
                index,
                length,
                style,
            } => ime.legacy.edits.style(index, length, style),
            Event::CursorPosition { index, anchor } => {
                ime.legacy.edits.selection = Some(ImeCommitSelection {
                    anchor,
                    caret: index,
                });
            }
            Event::DeleteSurroundingText { index, length } => {
                ime.legacy.edits.delete = Some((index, length))
            }
            Event::PreeditString { serial, text, .. } => {
                let mut events = events.with_ime_session(ime.session);
                let preedit = ime.legacy.edits.preedit(text);
                if ime.valid_serial(serial) {
                    events.push(UiEvent::Ime(preedit));
                }
            }
            Event::CommitString { serial, text } => {
                let mut events = events.with_ime_session(ime.session);
                let edits = std::mem::take(&mut ime.legacy.edits);
                if ime.valid_serial(serial) {
                    if let Some((index, length)) = edits.delete.filter(|(_, length)| *length != 0) {
                        let Some(editor) = &ime.last else { return };
                        let Some((offset, length)) = surrounding_delete(
                            editor,
                            index,
                            length,
                            &mut ime.legacy.absolute_backspace,
                        ) else {
                            return;
                        };
                        events.push(UiEvent::Ime(ImeEvent::DeleteRange { offset, length }));
                    }
                    if let Some(commit) = edits.commit(text) {
                        events.push(UiEvent::Ime(commit));
                    }
                }
            }
            Event::Keysym {
                serial,
                sym,
                state,
                modifiers,
                ..
            } if state <= 1 => {
                let sym = Keysym::new(sym);
                // Weston supplies the display serial for its virtual keyboard buttons.
                // Accept these navigation keys only while this editor has keyboard focus.
                if !(ime.valid_serial(serial)
                    || device.ime_target == device.keyboard_target
                        && panel_navigation_key(sym, modifiers))
                {
                    return;
                }
                let mut events = events.with_ime_session(ime.session);
                let modifiers = ime.legacy.modifiers.iter().enumerate().fold(
                    Modifiers::empty(),
                    |all, (bit, modifier)| {
                        if modifiers & (1 << bit) != 0 {
                            all | *modifier
                        } else {
                            all
                        }
                    },
                );
                events.push(UiEvent::Key(KeyEvent::logical(
                    if state == 1 {
                        KeyPhase::Down
                    } else {
                        KeyPhase::Up
                    },
                    plico_window::keycode::key_name(sym),
                    modifiers,
                )));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitive_fields_disable_surrounding_text() {
        for purpose in [
            Purpose::Password,
            Purpose::Pin,
            Purpose::OneTimeCode { numeric: true },
            Purpose::OneTimeCode { numeric: false },
        ] {
            assert!(content_v1(purpose).0.contains(Hint::SensitiveData));
        }
        assert!(!content_v1(Purpose::Normal).0.contains(Hint::SensitiveData));
    }

    #[test]
    fn delete_validates_relative_and_weston_backspace_byte_offsets() {
        let mut editor = ImeState {
            client_id: 1,
            cursor_area: [0.; 4],
            surrounding_text: "a好".into(),
            surrounding_cursor: 4,
            surrounding_anchor: 4,
            selection_utf16: 2..2,
            selection_reversed: false,
            marked_range_utf16: None,
            purpose: Purpose::Normal,
            multiline: false,
            completion: false,
            spellcheck: false,
        };
        let mut weston = false;
        assert_eq!(
            surrounding_delete(&editor, -3, 3, &mut weston),
            Some((-3, 3))
        );
        assert_eq!(
            surrounding_delete(&editor, -4, 1, &mut weston),
            Some((-4, 1))
        );
        assert_eq!(
            surrounding_delete(&editor, 1, 3, &mut weston),
            Some((-3, 3))
        );
        assert!(weston);
        assert_eq!(surrounding_delete(&editor, -2, 2, &mut weston), None);
        assert_eq!(surrounding_delete(&editor, 2, 2, &mut weston), None);
        editor.surrounding_cursor = 1;
        editor.surrounding_anchor = 0;
        assert_eq!(surrounding_delete(&editor, 0, 3, &mut weston), Some((0, 3)));
        editor.purpose = Purpose::Password;
        assert_eq!(surrounding_delete(&editor, -1, 1, &mut weston), None);
    }

    #[test]
    fn display_serial_exception_only_allows_unmodified_panel_navigation() {
        assert!(panel_navigation_key(Keysym::Left, 0));
        assert!(panel_navigation_key(Keysym::Tab, 0));
        assert!(!panel_navigation_key(Keysym::Tab, 1));
        assert!(!panel_navigation_key(Keysym::BackSpace, 0));
        assert!(!panel_navigation_key(Keysym::a, 0));
    }

    #[test]
    fn position_event_can_move_the_selection_without_inserting_text() {
        let selection = ImeCommitSelection {
            anchor: 1,
            caret: -2,
        };
        assert_eq!(
            Edits {
                selection: Some(selection),
                ..Default::default()
            }
            .commit(String::new()),
            Some(ImeEvent::CommitWithSelection {
                text: String::new(),
                selection
            }),
        );
        assert_eq!(
            Edits {
                delete: Some((-1, 1)),
                ..Default::default()
            }
            .commit(String::new()),
            None,
        );
    }

    #[test]
    fn preedit_styles_keep_valid_utf8_spans_for_only_one_update() {
        let mut edits = Edits::default();
        edits.style(0, 3, WEnum::Value(Style::Active));
        edits.style(3, 4, WEnum::Value(Style::Selection));
        edits.style(1, 2, WEnum::Value(Style::Incorrect));
        edits.style(u32::MAX, 1, WEnum::Value(Style::Default));
        assert_eq!(
            edits.preedit("漢🚀".into()),
            ImeEvent::StyledPreedit {
                text: "漢🚀".into(),
                cursor: None,
                spans: vec![
                    PreeditSpan {
                        range: 0..3,
                        style: PreeditStyle::Active
                    },
                    PreeditSpan {
                        range: 3..7,
                        style: PreeditStyle::Selection
                    },
                ],
            }
        );
        assert!(matches!(
            edits.preedit("新".into()),
            ImeEvent::Preedit { .. }
        ));
    }
}
