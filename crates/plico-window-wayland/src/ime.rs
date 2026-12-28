//! One text-input-v3 object per keyboard seat. The editor owns text,
//! selection and composition. Wayland batches edits until the corresponding done.

use super::{Sink, State};
use plico_renderer::{ImeEvent, ImeState, UiEvent, WidgetImePurpose as Purpose};

use wayland_client::{QueueHandle, globals::GlobalList, protocol::wl_seat::WlSeat};
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3::ZwpTextInputManagerV3 as Manager,
    zwp_text_input_v3::{
        ContentHint as Hint, ContentPurpose as Kind, Event, ZwpTextInputV3 as Input,
    },
};

wayland_client::delegate_noop!(State: Manager);

#[derive(Default)]
pub(super) struct Ime {
    manager: Option<Manager>,
    input: Option<Input>,
    entered: bool,
    last: Option<ImeState>,
    serial: u32,
    enabled_at: u32,
    session: u32,
    batch: Batch,
    legacy: legacy::Legacy,
}

#[derive(Default)]
struct Batch {
    delete: Option<(u32, u32)>,
    commit: Option<String>,
    preedit: Option<(String, i32, i32)>,
}

impl Batch {
    fn deliver(self, events: &mut dyn Sink) {
        if let Some((before, after)) = self.delete {
            events.push(UiEvent::Ime(ImeEvent::DeleteSurrounding {
                before_bytes: before as usize,
                after_bytes: after as usize,
            }));
        }
        if let Some(text) = self.commit {
            events.push(UiEvent::Ime(ImeEvent::Commit(text)));
        }
        if let Some((text, begin, end)) = self.preedit {
            let range = (begin as usize, end as usize);
            let cursor =
                (text.is_char_boundary(range.0) && text.is_char_boundary(range.1)).then_some(range);
            events.push(UiEvent::Ime(ImeEvent::Preedit { text, cursor }));
        }
    }
}

// Both protocols have distinct generated enum types. Keep the editor policy
// identical and name just the variants whose spelling differs between v1 and v3.
macro_rules! text_input_content {
    ($content:ident, $pin:ident, $completion:ident, $spelling:ident) => {
        fn $content(purpose: Purpose) -> (Hint, Kind) {
            let hidden = Hint::SensitiveData | Hint::HiddenText;
            let kind = match purpose {
                Purpose::Normal => Kind::Normal,
                Purpose::Password => return (hidden, Kind::Password),
                Purpose::Pin => return (hidden, Kind::$pin),
                Purpose::OneTimeCode { numeric } => {
                    return (
                        Hint::SensitiveData,
                        if numeric { Kind::Digits } else { Kind::Normal },
                    );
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

        fn editor_content(editor: &ImeState) -> (Hint, Kind) {
            let (mut hints, kind) = $content(editor.input.purpose);
            hints.set(Hint::Multiline, editor.input.multiline);
            if !hints.contains(Hint::SensitiveData) {
                hints.set(Hint::$completion, editor.input.completion);
                hints.set(Hint::$spelling, editor.input.spellcheck);
            }
            (hints, kind)
        }
    };
}
text_input_content!(content, Pin, Completion, Spellcheck);
mod legacy;

fn cursor_rect(editor: &ImeState) -> [i32; 4] {
    let [x, y, right, bottom] = editor.cursor_area;
    [
        x.floor() as i32,
        y.floor() as i32,
        (right - x).ceil().max(1.) as i32,
        (bottom - y).ceil().max(1.) as i32,
    ]
}

fn editor_context(editor: &ImeState) -> (&str, i32, i32) {
    surrounding(
        &editor.input.surrounding_text,
        editor.input.surrounding_cursor,
        editor.input.surrounding_anchor,
    )
}

// v3 caps surrounding text at 4000 bytes. Never split a code point or
// advertise a different selection when the complete selection cannot fit.
fn surrounding(text: &str, cursor: usize, anchor: usize) -> (&str, i32, i32) {
    const LIMIT: usize = 4000;
    if !text.is_char_boundary(cursor)
        || !text.is_char_boundary(anchor)
        || cursor.abs_diff(anchor) > LIMIT
    {
        return ("", 0, 0);
    }
    let start = cursor
        .min(anchor)
        .saturating_sub((LIMIT - cursor.abs_diff(anchor)) / 2)
        .min(text.len().saturating_sub(LIMIT));
    let start = text.ceil_char_boundary(start);
    let end = text.floor_char_boundary((start + LIMIT).min(text.len()));
    if text[start..end].contains('\0') {
        return ("", 0, 0);
    }
    (
        &text[start..end],
        (cursor - start) as i32,
        (anchor - start) as i32,
    )
}

impl Ime {
    pub fn new(globals: &GlobalList, qh: &QueueHandle<State>) -> Self {
        let manager = globals.bind(qh, 1..=1, ()).ok();
        Self {
            legacy: if manager.is_none() {
                legacy::Legacy::bind(globals, qh)
            } else {
                legacy::Legacy::default()
            },
            manager,
            ..Default::default()
        }
    }
    pub fn attach(&mut self, seat: &WlSeat, qh: &QueueHandle<State>) {
        if let Some(manager) = &self.manager {
            self.input = Some(manager.get_text_input(seat, qh, ()));
        } else {
            self.legacy.attach(qh);
        }
    }
    pub fn detach(&mut self, events: &mut dyn Sink) {
        self.leave(events);
        if let Some(input) = self.input.take() {
            input.destroy();
            self.serial = 0;
        }
        // v1 keeps the same object across keyboard capability changes.
        // Its compositor can still reply with serials from before detach.
    }
    pub(super) fn leave(&mut self, events: &mut dyn Sink) {
        self.entered = false;
        self.batch = Batch::default();
        if let Some(previous) = self.last.take() {
            events.disable_ime(previous.client_id);
        }
    }
    pub fn composing(&self) -> bool {
        self.last
            .as_ref()
            .is_some_and(|s| s.input.marked_range_utf16.is_some())
    }
    pub fn entered(&self) -> bool {
        self.entered
    }
    pub fn accepts_edit(&self, session: u32, client: Option<u64>) -> bool {
        self.entered
            && session == self.session
            && self
                .last
                .as_ref()
                .is_some_and(|s| Some(s.client_id) == client)
    }
    pub fn sync(&mut self, next: Option<ImeState>, events: &mut dyn Sink) {
        let Some(input) = &self.input else { return };
        if self.last == next {
            return;
        }
        let switched =
            self.last.as_ref().map(|s| s.client_id) != next.as_ref().map(|s| s.client_id);
        if switched && let Some(previous) = self.last.take() {
            input.disable();
            input.commit();
            self.serial = self.serial.wrapping_add(1);
            self.batch = Batch::default();
            events.disable_ime(previous.client_id);
        }
        let Some(s) = next else { return };
        if switched {
            input.enable();
        }
        let (hints, kind) = editor_content(&s);
        if !hints.contains(Hint::SensitiveData) {
            let (text, cursor, anchor) = editor_context(&s);
            input.set_surrounding_text(text.to_owned(), cursor, anchor);
        }
        input.set_content_type(hints, kind);
        let [x, y, width, height] = cursor_rect(&s);
        input.set_cursor_rectangle(x, y, width, height);
        input.commit();
        self.serial = self.serial.wrapping_add(1);
        if switched {
            self.begin_session(self.serial, events);
        }
        self.last = Some(s);
    }

    fn valid_serial(&self, serial: u32) -> bool {
        serial.wrapping_sub(self.enabled_at) <= self.serial.wrapping_sub(self.enabled_at)
    }

    fn begin_session(&mut self, serial: u32, events: &mut dyn Sink) {
        self.enabled_at = serial;
        self.session = self.session.wrapping_add(1);
        events.push(UiEvent::Ime(ImeEvent::Enabled));
    }
}

wayland_event!(Input, (), |state, input, event, _, _| {
    let target = if let Event::Enter { surface } = &event {
        state.owner(surface)
    } else {
        None
    };
    let Some(d) = state
        .devices
        .iter_mut()
        .find(|d| d.ime.input.as_ref() == Some(input))
    else {
        return;
    };
    if matches!(event, Event::Enter { .. }) {
        d.ime_target = target;
        d.ime.entered = target.is_some();
        return;
    }
    let Some(w) = d.ime_target.and_then(|key| state.windows.get_mut(&key)) else {
        return;
    };
    let ime = &mut d.ime;
    match event {
        Event::Leave { .. } => {
            d.ime_target = None;
            ime.leave(&mut w.input_from(d.id));
        }
        _ if !ime.entered || ime.last.is_none() => {}
        Event::PreeditString {
            text,
            cursor_begin,
            cursor_end,
        } => ime.batch.preedit = Some((text.unwrap_or_default(), cursor_begin, cursor_end)),
        Event::CommitString { text } => ime.batch.commit = text,
        Event::DeleteSurroundingText {
            before_length,
            after_length,
        } => ime.batch.delete = Some((before_length, after_length)),
        Event::Done { serial } => {
            let batch = std::mem::take(&mut ime.batch);
            // Accept delayed edits for this client but never an old editor.
            if ime.valid_serial(serial) {
                batch.deliver(&mut w.input_from(d.id).with_ime_session(ime.session));
            }
        }
        _ => {}
    }
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_context_preserves_reversed_selection() {
        let text = "世界".repeat(1800);
        for (cursor, anchor) in [(0, 6), (5880, 4890), (text.len(), text.len() - 3)] {
            let (context, c, a) = surrounding(&text, cursor, anchor);
            assert!(context.len() <= 4000 && context.len() >= 3996);
            assert_eq!(c - a, cursor as i32 - anchor as i32);
            assert!(context.is_char_boundary(c as usize) && context.is_char_boundary(a as usize));
        }
        assert_eq!(surrounding(&text, 0, 4020), ("", 0, 0));
        assert_eq!(surrounding(&text, 1, 3), ("", 0, 0));
    }

    #[test]
    fn sensitive_fields_never_offer_surrounding_text() {
        for purpose in [
            Purpose::Password,
            Purpose::Pin,
            Purpose::OneTimeCode { numeric: false },
            Purpose::OneTimeCode { numeric: true },
        ] {
            assert!(content(purpose).0.contains(Hint::SensitiveData));
        }
    }

    #[test]
    fn edits_are_delivered_in_protocol_order_with_byte_offsets() {
        let mut events = Vec::new();
        Batch {
            delete: Some((3, 0)),
            commit: Some("中".into()),
            preedit: Some(("文".into(), 0, 3)),
        }
        .deliver(&mut events);
        std::assert_matches!(&events[..],[
            UiEvent::Ime(ImeEvent::DeleteSurrounding{before_bytes:3,after_bytes:0}),
            UiEvent::Ime(ImeEvent::Commit(c)),
            UiEvent::Ime(ImeEvent::Preedit{text,cursor:Some((0,3))})
        ] if c=="中" && text=="文");
    }

    #[test]
    fn queued_edits_do_not_cross_an_editor_switch_or_restart() {
        let mut ime = Ime {
            entered: true,
            session: 7,
            last: Some(ImeState::new(10, [0.; 4])),
            ..Default::default()
        };
        let mut events = plico_window::WindowEvents::default();
        let mut writer = super::super::Writer {
            seat: 0,
            events: &mut events,
            stamp: plico_window::InputStamp::Ime(ime.session),
        };
        Batch {
            delete: Some((1, 0)),
            commit: Some("old".into()),
            preedit: Some(("new".into(), 0, 3)),
        }
        .deliver(&mut writer);
        assert_eq!(events.0.len(), 3);
        for event in &events.0 {
            let plico_window::InputStamp::Ime(session) = event.stamp else {
                panic!("IME edit lost its input session");
            };
            assert!(ime.accepts_edit(session, Some(10)));
            assert!(!ime.accepts_edit(session, Some(11)));
        }
        ime.session += 1;
        assert!(!ime.accepts_edit(7, Some(10)));
        assert!(ime.accepts_edit(8, Some(10)));
        ime.leave(&mut Vec::new());
        assert!(!ime.accepts_edit(8, Some(10)));
    }

    #[test]
    fn reused_v1_object_rejects_replies_from_before_keyboard_detach() {
        let mut ime = Ime {
            serial: u32::MAX,
            enabled_at: u32::MAX - 3,
            ..Default::default()
        };
        assert!(ime.valid_serial(u32::MAX));
        let mut events = Vec::new();
        ime.detach(&mut events);
        assert_eq!(ime.serial, u32::MAX);
        ime.serial = ime.serial.wrapping_add(1);
        ime.begin_session(ime.serial, &mut events);
        assert!(!ime.valid_serial(u32::MAX));
        assert!(!ime.valid_serial(1));
        assert!(ime.valid_serial(0));
        assert_eq!(events, [UiEvent::Ime(ImeEvent::Enabled)]);
    }
}
