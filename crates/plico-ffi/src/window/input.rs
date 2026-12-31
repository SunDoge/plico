use super::INPUT;
use crate::{
    abi::{Bytes, Rect, input, utf8},
    error::{Error, Result, argument, boundary},
};
use plico::{CursorStyle, TextInputSnapshot, WidgetImePurpose};
#[cfg(target_os = "macos")]
use plico_renderer::ClipboardRequest;
use plico_renderer::ImeState;

#[derive(Default)]
pub(super) struct Input {
    pub cursor: CursorStyle,
    pub ime: Option<ImeState>,
    pub in_event: bool,
    #[cfg(target_os = "macos")]
    pub clipboard: Option<ClipboardRequest>,
    #[cfg(not(target_os = "macos"))]
    pub clipboard: super::clipboard::Clipboard,
}

fn edit(id: u64, f: impl FnOnce(&mut Input) -> Result<()>) -> i32 {
    boundary(|| {
        let state = INPUT.with(|handles| handles.get(id))?;
        let mut state = state.try_borrow_mut().map_err(|_| Error::Busy)?;
        f(&mut state)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn plico_window_cursor_v1(window: u64, cursor: u32) -> i32 {
    edit(window, |state| {
        state.cursor = match cursor {
            0 => CursorStyle::Default,
            1 => CursorStyle::Pointer,
            2 => CursorStyle::Text,
            3 => CursorStyle::Crosshair,
            4 => CursorStyle::Move,
            5 => CursorStyle::Wait,
            6 => CursorStyle::NotAllowed,
            7 => CursorStyle::EwResize,
            8 => CursorStyle::NsResize,
            9 => CursorStyle::Grab,
            10 => CursorStyle::Grabbing,
            11 => CursorStyle::Hidden,
            _ => return Err(argument("unknown cursor")),
        };
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_window_clipboard_v1(
    window: u64,
    operation: u32,
    text: *const u8,
    len: usize,
) -> i32 {
    edit(window, |state| {
        if !std::mem::take(&mut state.in_event) {
            return Err(argument("one clipboard request is allowed per input event"));
        }
        let write = match operation {
            0 => None,
            1 => Some(unsafe { utf8(text, len)? }),
            _ => return Err(argument("unknown clipboard operation")),
        };
        #[cfg(target_os = "macos")]
        {
            state.clipboard = Some(match write {
                None => ClipboardRequest::Read,
                Some(text) => ClipboardRequest::Write(text.to_owned()),
            });
        }
        #[cfg(not(target_os = "macos"))]
        state.clipboard.request(write)?;
        Ok(())
    })
}

#[repr(C)]
pub struct Ime {
    client: u64,
    caret: Rect,
    text: Bytes,
    cursor: usize,
    anchor: usize,
    purpose: u32,
    flags: u32,
}

impl Ime {
    unsafe fn snapshot(&self) -> Result<ImeState> {
        let rect = self.caret;
        if self.client == 0 || !rect.valid() || self.flags & !7 != 0 {
            return Err(argument("invalid IME client, caret or flags"));
        }
        let text = unsafe { self.text.utf8()? };
        if !text.is_char_boundary(self.cursor) || !text.is_char_boundary(self.anchor) {
            return Err(argument("IME selection must use UTF-8 boundaries"));
        }
        let mut state = ImeState::new(
            self.client,
            [
                rect.x.into(),
                rect.y.into(),
                (rect.x + rect.width).into(),
                (rect.y + rect.height).into(),
            ],
        );
        let purpose = match self.purpose {
            0 => WidgetImePurpose::Normal,
            1 => WidgetImePurpose::Password,
            2 => WidgetImePurpose::Number,
            3 => WidgetImePurpose::Email,
            4 => WidgetImePurpose::Url,
            5 => WidgetImePurpose::Terminal,
            _ => return Err(argument("invalid IME purpose")),
        };
        if purpose != WidgetImePurpose::Password {
            let (left, right) = text.split_at(self.cursor);
            let mut snapshot = TextInputSnapshot::around(left, right, self.anchor);
            let start = self.anchor.min(self.cursor);
            let end = self.anchor.max(self.cursor);
            let lo = text[..start].encode_utf16().count();
            snapshot.selection_utf16 = lo..lo + text[start..end].encode_utf16().count();
            snapshot.selection_reversed = self.cursor < self.anchor;
            snapshot.multiline = self.flags & 1 != 0;
            snapshot.completion = self.flags & 2 != 0;
            snapshot.spellcheck = self.flags & 4 != 0;
            state.input = snapshot;
        }
        state.input.purpose = purpose;
        Ok(state)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_window_ime_v1(window: u64, ime: *const Ime) -> i32 {
    edit(window, |state| {
        let next = if ime.is_null() {
            None
        } else {
            let ime = &unsafe { input(ime, 1)? }[0];
            Some(unsafe { ime.snapshot()? })
        };
        #[cfg(not(target_os = "macos"))]
        if state.ime.as_ref().map(|s| s.client_id) != next.as_ref().map(|s| s.client_id) {
            state.clipboard.cancel_pastes();
        }
        state.ime = next;
        Ok(())
    })
}
