//! Flat event records borrow their strings from a live native event.
use crate::abi::{Bytes, Size};
use plico_renderer::{
    ColorScheme, GestureEvent, GesturePhase, ImeEvent, KeyPhase, Point, PointerPhase, PointerType,
    UiEvent, WheelDeltaMode,
};

#[repr(C)]
#[derive(Default)]
pub struct Event {
    pub window: u64,
    pub kind: u32,
    modifiers: u32,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    pointer: u64,
    device: u32,
    button: u32,
    buttons: u32,
    flags: u32,
    key: Bytes,
    code: Bytes,
    text: Bytes,
    start: i64,
    end: i64,
    size: Size,
    scale: f32,
    phase: u32,
}

fn phase(value: GesturePhase) -> u32 {
    match value {
        GesturePhase::Started => 1,
        GesturePhase::Changed => 2,
        GesturePhase::Ended => 3,
        GesturePhase::Cancelled => 4,
    }
}

impl Event {
    pub fn close(window: u64) -> Self {
        Self {
            window,
            kind: 1,
            ..Self::default()
        }
    }

    fn position(&mut self, position: Point) {
        self.x = position.x as f32;
        self.y = position.y as f32;
    }

    fn ime(&mut self, event: &ImeEvent) -> u32 {
        match event {
            ImeEvent::Enabled => 17,
            ImeEvent::Disabled => 18,
            ImeEvent::Preedit { text, cursor } | ImeEvent::StyledPreedit { text, cursor, .. } => {
                self.text = Bytes::borrowed(text);
                (self.start, self.end) = cursor.map_or((-1, -1), |(a, b)| (a as i64, b as i64));
                19
            }
            ImeEvent::Commit(text) => {
                self.text = Bytes::borrowed(text);
                20
            }
            ImeEvent::CommitWithSelection { text, selection } => {
                self.text = Bytes::borrowed(text);
                self.start = selection.anchor.into();
                self.end = selection.caret.into();
                21
            }
            ImeEvent::SelectRange(range) => {
                self.start = range.start as i64;
                self.end = range.end as i64;
                22
            }
            ImeEvent::DeleteSurrounding {
                before_bytes,
                after_bytes,
            } => {
                self.start = *before_bytes as i64;
                self.end = *after_bytes as i64;
                23
            }
            ImeEvent::DeleteRange { offset, length } => {
                self.start = *offset as i64;
                self.end = *length as i64;
                24
            }
        }
    }

    fn gesture(&mut self, event: GestureEvent) -> u32 {
        if let Some(point) = event.position() {
            self.position(point);
            self.flags = 1;
        }
        match event {
            GestureEvent::Pinch {
                delta, phase: p, ..
            }
            | GestureEvent::Rotation {
                delta, phase: p, ..
            } => {
                self.dx = delta as f32;
                self.phase = phase(p);
                if matches!(event, GestureEvent::Pinch { .. }) {
                    25
                } else {
                    26
                }
            }
            GestureEvent::Pan {
                delta_x,
                delta_y,
                phase: p,
                ..
            } => {
                self.dx = delta_x as f32;
                self.dy = delta_y as f32;
                self.phase = phase(p);
                27
            }
            GestureEvent::Hold {
                fingers, phase: p, ..
            } => {
                self.start = fingers.unwrap_or(0).into();
                self.phase = phase(p);
                28
            }
            GestureEvent::DoubleTap => 29,
            GestureEvent::Pressure { pressure, stage } => {
                self.dx = pressure as f32;
                self.start = stage;
                30
            }
        }
    }

    pub fn from_native(window: u64, event: &UiEvent) -> Option<Self> {
        let mut out = Self {
            window,
            ..Self::default()
        };
        out.kind = match event {
            UiEvent::WindowMetrics(m) => {
                out.size = Size {
                    width: m.logical_width as f32,
                    height: m.logical_height as f32,
                };
                out.scale = m.scale_factor as f32;
                out.flags = u32::from(m.focused)
                    | (u32::from(m.maximized) << 1)
                    | (u32::from(m.fullscreen) << 2)
                    | (u32::from(m.occluded) << 3)
                    | (u32::from(m.reduced_motion) << 4)
                    | (u32::from(m.color_scheme == Some(ColorScheme::Dark)) << 5);
                2
            }
            UiEvent::Focus(focused) => {
                out.flags = u32::from(*focused);
                3
            }
            UiEvent::Pointer(p) => {
                out.position(p.position);
                out.button = p.button.map_or(0, |b| b.mask());
                out.buttons = p.buttons;
                out.modifiers = p.modifiers.bits().into();
                let id = p.properties.id;
                out.pointer = u64::from(id.hi) << 32 | u64::from(id.lo);
                out.device = match p.properties.pointer_type {
                    PointerType::Unknown => 0,
                    PointerType::Mouse => 1,
                    PointerType::Touch => 2,
                    PointerType::Pen => 3,
                };
                out.flags = u32::from(p.properties.primary);
                match p.phase {
                    PointerPhase::Enter => 4,
                    PointerPhase::Move => 5,
                    PointerPhase::Down => 6,
                    PointerPhase::Up => 7,
                    PointerPhase::Cancel => 8,
                    PointerPhase::Leave => 9,
                }
            }
            UiEvent::Wheel(w) => {
                out.position(w.position);
                out.dx = w.delta_x as f32;
                out.dy = w.delta_y as f32;
                out.flags = u32::from(w.delta_mode == WheelDeltaMode::Line);
                out.phase = phase(w.phase);
                out.modifiers = w.modifiers.bits().into();
                10
            }
            UiEvent::Key(k) => {
                out.key = Bytes::borrowed(&k.key);
                out.code = Bytes::borrowed(&k.code);
                out.text = k
                    .text
                    .as_deref()
                    .map_or_else(Bytes::default, Bytes::borrowed);
                out.modifiers = k.modifiers.bits().into();
                out.flags = u32::from(k.repeat) | (u32::from(k.synthetic) << 1);
                match k.phase {
                    KeyPhase::Down => 11,
                    KeyPhase::Up => 12,
                }
            }
            UiEvent::TextInput(text) | UiEvent::Paste(text) => {
                out.text = Bytes::borrowed(text);
                if matches!(event, UiEvent::TextInput(_)) {
                    13
                } else {
                    14
                }
            }
            UiEvent::ModifiersChanged(m) => {
                out.modifiers = m.bits().into();
                15
            }
            UiEvent::RelativeMotion(m) => {
                out.dx = m.delta.0 as f32;
                out.dy = m.delta.1 as f32;
                16
            }
            UiEvent::Ime(ime) => out.ime(ime),
            UiEvent::Gesture(gesture) => out.gesture(*gesture),
            _ => return None,
        };
        Some(out)
    }
}
