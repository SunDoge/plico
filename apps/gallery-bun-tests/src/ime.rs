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

fn utf16_offset(text: &str, offset: f64) -> Result<usize> {
    if offset.fract() != 0. || offset < 0. {
        return Err(Error::from_reason(
            "IME offset must be a UTF-16 character boundary inside the preedit",
        ));
    }
    let target = offset as usize;
    let mut utf16 = 0usize;
    for (byte, ch) in text.char_indices() {
        if utf16 == target {
            return Ok(byte);
        }
        utf16 += ch.len_utf16();
    }
    if utf16 == target {
        Ok(text.len())
    } else {
        Err(Error::from_reason(
            "IME offset must be a UTF-16 character boundary inside the preedit",
        ))
    }
}

pub(crate) fn preedit_event(text: String, selection: Option<ImeSelection>) -> Result<UiEvent> {
    let cursor = match selection {
        Some(range) => Some((
            utf16_offset(&text, range.anchor)?,
            utf16_offset(&text, range.head)?,
        )),
        None => None,
    };
    Ok(UiEvent::Ime(ImeEvent::Preedit { text, cursor }))
}

#[napi]
impl Session {
    #[napi]
    pub fn ime_preedit(&mut self, text: String, selection: Option<ImeSelection>) -> Result<()> {
        self.tester
            .dispatch_event(preedit_event(text, selection)?)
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
        self.tester.ime_state().map(Into::into)
    }
}

impl From<plico_renderer::ImeState> for ImeSnapshot {
    fn from(state: plico_renderer::ImeState) -> Self {
        let [left, top, right, bottom] = state.cursor_area;
        let start = state.selection_utf16.start as f64;
        let end = state.selection_utf16.end as f64;
        Self {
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
        }
    }
}
