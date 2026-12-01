//! Drive composition through the same events and queries as a window host.
use crate::session::{Bounds, Session, test_error};
use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_renderer::platform::event::{ImeEvent, UiEvent};

/// Endpoints in JavaScript string (UTF-16) units. Head may precede anchor.
#[napi(object)]
pub struct ImeSelection {
    pub anchor: f64,
    pub head: f64,
}

#[napi(object, object_from_js = false)]
pub struct ImeSnapshot {
    pub caret: Bounds,
    pub surrounding_text: String,
    pub selection: ImeSelection,
    pub marked: Option<ImeSelection>,
    pub multiline: bool,
}

fn byte_offset(text: &str, offset: f64) -> Result<usize> {
    let mut units = 0usize;
    for (byte, ch) in text.char_indices() {
        if units as f64 == offset {
            return Ok(byte);
        }
        units += ch.len_utf16();
    }
    if units as f64 == offset {
        Ok(text.len())
    } else {
        Err(Error::from_reason(
            "IME offset must be a UTF-16 character boundary inside the preedit",
        ))
    }
}

#[napi]
impl Session {
    #[napi]
    pub fn ime_preedit(&mut self, text: String, selection: Option<ImeSelection>) -> Result<()> {
        let cursor = match selection {
            Some(s) => Some((byte_offset(&text, s.anchor)?, byte_offset(&text, s.head)?)),
            None => None,
        };
        self.tester
            .dispatch_event(UiEvent::Ime(ImeEvent::Preedit { text, cursor }))
            .map(drop)
            .map_err(test_error)
    }

    #[napi]
    pub fn ime_commit(&mut self, text: String) -> Result<()> {
        self.tester
            .dispatch_event(UiEvent::Ime(ImeEvent::Commit(text)))
            .map(drop)
            .map_err(test_error)
    }

    #[napi]
    pub fn ime_state(&self) -> Option<ImeSnapshot> {
        let state = self.tester.ime_state()?;
        let [left, top, right, bottom] = state.cursor_area;
        let start = state.selection_utf16.start as f64;
        let end = state.selection_utf16.end as f64;
        Some(ImeSnapshot {
            caret: Bounds {
                left,
                top,
                right,
                bottom,
            },
            surrounding_text: state.surrounding_text,
            selection: if state.selection_reversed {
                ImeSelection {
                    anchor: end,
                    head: start,
                }
            } else {
                ImeSelection {
                    anchor: start,
                    head: end,
                }
            },
            marked: state.marked_range_utf16.map(|r| ImeSelection {
                anchor: r.start as f64,
                head: r.end as f64,
            }),
            multiline: state.multiline,
        })
    }
}
