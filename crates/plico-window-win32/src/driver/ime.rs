//! IMM32 composition, following MyGO internal/windows/surface.go (492277acc).
use super::*;
use plico_renderer::{ImeEvent, ImeState};
use plico_window::{InputStamp, WindowEvent};
use std::cell::Cell;
use windows_sys::Win32::UI::Input::Ime::*;

#[derive(Default)]
pub struct Composition {
    client: Cell<Option<u64>>,
    marked: Cell<bool>,
    spot: Cell<Option<(i32, i32)>>,
}
struct Context(HWND, HIMC);
impl Context {
    fn get(h: HWND) -> Option<Self> {
        // SAFETY: the caller owns the HWND on this thread.
        let im = unsafe { ImmGetContext(h) };
        (!im.is_null()).then_some(Self(h, im))
    }
    fn text(&self, which: u32) -> Vec<u16> {
        // SAFETY: IMM32 returns byte counts. Only use the units actually
        // written, even if the composition changes between the two queries.
        unsafe {
            let bytes = ImmGetCompositionStringW(self.1, which, null_mut(), 0);
            if bytes <= 0 {
                return vec![];
            }
            let mut buf = vec![0u16; bytes as usize / 2];
            let written = ImmGetCompositionStringW(
                self.1,
                which,
                buf.as_mut_ptr().cast(),
                buf.len() as u32 * 2,
            );
            buf.truncate(written.max(0) as usize / 2);
            buf
        }
    }
}
impl Drop for Context {
    fn drop(&mut self) {
        unsafe {
            ImmReleaseContext(self.0, self.1);
        }
    }
}
impl Composition {
    pub fn sync(&self, h: HWND, state: Option<ImeState>, scale: f64) {
        let id = state.as_ref().map(|s| s.client_id);
        if self.client.get() != id {
            if self.marked.replace(false)
                && let Some(ctx) = Context::get(h)
            {
                unsafe {
                    ImmNotifyIME(ctx.1, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
                }
            }
            self.client.set(id);
            self.spot.set(None);
        }
        if let Some(s) = state {
            let [x, _, _, y] = s.cursor_area;
            let pos = ((x * scale).round() as i32, (y * scale).round() as i32);
            if self.spot.get() != Some(pos)
                && let Some(ctx) = Context::get(h)
            {
                let form = CANDIDATEFORM {
                    dwStyle: CFS_CANDIDATEPOS,
                    ptCurrentPos: POINT { x: pos.0, y: pos.1 },
                    ..Default::default()
                };
                if unsafe { ImmSetCandidateWindow(ctx.1, &form) } != 0 {
                    self.spot.set(Some(pos));
                }
            }
        }
    }
    pub fn message(&self, h: HWND, i: &Inbox, m: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        let client = self.client.get()?;
        let send = |edit| {
            i.events.borrow_mut().0.push(WindowEvent {
                seat: 0,
                stamp: InputStamp::ImeClient(client),
                event: UiEvent::Ime(edit),
            })
        };
        match m {
            WM_IME_SETCONTEXT => {
                return Some(unsafe {
                    DefWindowProcW(h, m, wp, lp & !(ISC_SHOWUICOMPOSITIONWINDOW as isize))
                });
            }
            WM_IME_STARTCOMPOSITION => {
                self.spot.set(None);
                send(ImeEvent::Enabled);
            }
            WM_IME_COMPOSITION => {
                let ctx = Context::get(h)?;
                if lp as u32 & GCS_RESULTSTR != 0 {
                    self.marked.set(false);
                    send(ImeEvent::Commit(String::from_utf16_lossy(
                        &ctx.text(GCS_RESULTSTR),
                    )));
                }
                if lp as u32 & (GCS_COMPSTR | GCS_CURSORPOS) != 0 {
                    let units = ctx.text(GCS_COMPSTR);
                    let pos =
                        unsafe { ImmGetCompositionStringW(ctx.1, GCS_CURSORPOS, null_mut(), 0) };
                    let text = String::from_utf16_lossy(&units);
                    let cursor = caret(&units, pos).map(|byte| (byte, byte));
                    self.marked.set(!text.is_empty());
                    send(ImeEvent::Preedit { text, cursor });
                }
            }
            WM_IME_ENDCOMPOSITION => {
                if self.marked.replace(false) {
                    send(ImeEvent::Preedit {
                        text: String::new(),
                        cursor: None,
                    });
                }
                send(ImeEvent::Disabled);
            }
            _ => return None,
        }
        Some(0)
    }
}

/// IMM reports UTF-16 code units. Plico marks byte offsets in UTF-8.
fn caret(units: &[u16], position: i32) -> Option<usize> {
    let mut end = usize::try_from(position).ok()?.min(units.len());
    if end > 0
        && (0xd800..=0xdbff).contains(&units[end - 1])
        && units
            .get(end)
            .is_some_and(|c| (0xdc00..=0xdfff).contains(c))
    {
        end -= 1;
    }
    Some(String::from_utf16_lossy(&units[..end]).len())
}

#[test]
fn preedit_caret_never_splits_a_surrogate_pair() {
    let units: Vec<_> = "你🦀a".encode_utf16().collect();
    assert_eq!(caret(&units, -1), None);
    assert_eq!(caret(&units, 0), Some(0));
    assert_eq!(caret(&units, 2), Some(3));
    assert_eq!(caret(&units, 3), Some(7));
    assert_eq!(caret(&units, 10), Some(8));
}
