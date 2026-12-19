//! XIM on the existing XCB connection. Only the focused text client owns an IC.
//! Create replies carry no request id, so keep exactly one creation outstanding.
use super::*;
use plico_renderer::{ImeEvent, ImeState};
use plico_window::{InputStamp, WindowEvent};
use x11rb::protocol::Event;
use xim::{
    AttributeName as Attr, Client as _, ClientError, ClientHandler, InputStyle, x11rb::X11rbClient,
};

type Protocol = X11rbClient<Arc<XCBConnection>>;
type Target = (Window, u64);

pub struct Ime {
    protocol: Protocol,
    state: State,
}

#[derive(Default)]
struct State {
    method: Option<u16>,
    creating: Option<Target>,
    target: Option<Target>,
    context: Option<u16>,
    spot: [i16; 2],
    preedit: String,
    events: Vec<(Target, Reply)>,
}
enum Reply {
    Key(KeyPressEvent),
    Edit(ImeEvent),
}

impl Ime {
    pub fn connect(conn: Arc<XCBConnection>, screen: usize) -> Option<Self> {
        let name = std::env::var("XMODIFIERS").ok()?;
        let name = name.strip_prefix("@im=")?;
        if name.is_empty() || name == "none" {
            return None;
        }
        let protocol = Protocol::init(conn, screen, Some(name)).ok()?;
        Some(Self {
            protocol,
            state: State::default(),
        })
    }

    pub fn sync(
        &mut self,
        window: Window,
        scale: f64,
        state: Option<ImeState>,
    ) -> Result<(), ClientError> {
        let target = state.as_ref().map(|s| (window, s.client_id));
        if target.is_none() && !self.state.target.is_some_and(|(id, _)| id == window) {
            return Ok(());
        }
        let changed = target != self.state.target;
        if changed {
            if let (Some(im), Some(ic)) = (self.state.method, self.state.context.take()) {
                self.protocol.unset_focus(im, ic)?;
                self.protocol.destroy_ic(im, ic)?;
            }
            self.state.target = target;
            self.state.preedit.clear();
        }
        if let Some(s) = state {
            let [x, _, _, y] = s.cursor_area;
            let spot = [x, y].map(|v| (v * scale).round() as i16);
            if spot != self.state.spot {
                self.state.spot = spot;
                self.state.position(&mut self.protocol)?;
            }
            self.state.create(&mut self.protocol)?;
        }
        Ok(())
    }

    fn filter(&mut self, event: &Event) -> Result<bool, ClientError> {
        if let Event::KeyPress(key) | Event::KeyRelease(key) = event
            && let (Some(im), Some(ic), Some((id, _))) =
                (self.state.method, self.state.context, self.state.target)
            && key.event == id
        {
            self.protocol
                .forward_event(im, ic, xim::ForwardEventFlag::empty(), key)?;
            return Ok(true);
        }
        self.protocol.filter_event(event, &mut self.state)
    }
}

impl X11Loop {
    pub(super) fn filter_ime(&mut self, event: &Event) -> bool {
        let Some(ime) = self.ime.as_mut() else {
            return false;
        };
        let Ok(consumed) = ime.filter(event) else {
            self.ime = None;
            return false;
        };
        let replies = std::mem::take(&mut ime.state.events);
        for ((window, client), reply) in replies {
            match reply {
                Reply::Key(mut key) => {
                    key.event = window;
                    self.event(if key.response_type & 127 == KEY_PRESS_EVENT {
                        Event::KeyPress(key)
                    } else {
                        Event::KeyRelease(key)
                    });
                }
                Reply::Edit(edit) => {
                    if let Some(w) = self
                        .windows
                        .values_mut()
                        .find(|w| w.surface.id.get() == window)
                    {
                        w.events.0.push(WindowEvent {
                            seat: 0,
                            event: UiEvent::Ime(edit),
                            stamp: InputStamp::ImeClient(client),
                        });
                    }
                }
            }
        }
        consumed
    }
}

impl State {
    fn create(&mut self, c: &mut Protocol) -> Result<(), ClientError> {
        if let (Some(im), Some((window, _)), None, None) =
            (self.method, self.target, self.creating, self.context)
        {
            let attrs = c
                .build_ic_attributes()
                .push(
                    Attr::InputStyle,
                    InputStyle::PREEDIT_CALLBACKS | InputStyle::STATUS_NOTHING,
                )
                .push(Attr::ClientWindow, window)
                .push(Attr::FocusWindow, window)
                .build();
            c.create_ic(im, attrs)?;
            self.creating = self.target;
        }
        Ok(())
    }

    fn position(&self, c: &mut Protocol) -> Result<(), ClientError> {
        if let (Some(im), Some(ic)) = (self.method, self.context) {
            let [x, y] = self.spot;
            let attrs = c
                .build_ic_attributes()
                .nested_list(Attr::PreeditAttributes, |b| {
                    b.push(Attr::SpotLocation, xim::Point { x, y });
                })
                .build();
            c.set_ic_values(im, ic, attrs)?;
        }
        Ok(())
    }

    fn emit(&mut self, ic: u16, reply: Reply) {
        if let Some(target) = self.target
            && self.context == Some(ic)
        {
            self.events.push((target, reply));
        }
    }
}

// XIM replacement offsets count characters. Plico selections count UTF-8 bytes.
fn replace(text: &mut String, start: i32, len: i32, inserted: &str, caret: i32) -> ImeEvent {
    let byte = |s: &str, index: i32| {
        s.char_indices()
            .nth(index.max(0) as usize)
            .map_or(s.len(), |(i, _)| i)
    };
    let first = byte(text, start);
    let end = byte(text, start.saturating_add(len.max(0)));
    text.replace_range(first..end, inserted);
    let at = byte(text, caret);
    ImeEvent::Preedit {
        text: text.clone(),
        cursor: Some((at, at)),
    }
}

impl ClientHandler<Protocol> for State {
    fn handle_connect(&mut self, c: &mut Protocol) -> Result<(), ClientError> {
        let locale = ["LC_ALL", "LC_CTYPE", "LANG"]
            .into_iter()
            .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
            .unwrap_or_else(|| "en_US.UTF-8".into());
        c.open(&locale)
    }
    fn handle_open(&mut self, c: &mut Protocol, im: u16) -> Result<(), ClientError> {
        self.method = Some(im);
        self.create(c)
    }
    fn handle_create_ic(&mut self, c: &mut Protocol, im: u16, ic: u16) -> Result<(), ClientError> {
        if self.creating.take() != self.target || self.target.is_none() {
            c.destroy_ic(im, ic)?;
            return self.create(c);
        }
        self.context = Some(ic);
        self.position(c)?;
        c.set_focus(im, ic)?;
        self.emit(ic, Reply::Edit(ImeEvent::Enabled));
        Ok(())
    }
    fn handle_disconnect(&mut self) {
        *self = Self::default();
    }
    fn handle_forward_event(
        &mut self,
        _: &mut Protocol,
        _: u16,
        ic: u16,
        _: xim::ForwardEventFlag,
        key: KeyPressEvent,
    ) -> Result<(), ClientError> {
        self.emit(ic, Reply::Key(key));
        Ok(())
    }
    fn handle_commit(
        &mut self,
        _: &mut Protocol,
        _: u16,
        ic: u16,
        text: &str,
    ) -> Result<(), ClientError> {
        if self.context == Some(ic) {
            self.preedit.clear();
            self.emit(ic, Reply::Edit(ImeEvent::Commit(text.into())));
        }
        Ok(())
    }
    fn handle_preedit_draw(
        &mut self,
        _: &mut Protocol,
        _: u16,
        ic: u16,
        caret: i32,
        start: i32,
        len: i32,
        _: xim::PreeditDrawStatus,
        text: &str,
        _: Vec<xim::Feedback>,
    ) -> Result<(), ClientError> {
        if self.context == Some(ic) {
            let edit = replace(&mut self.preedit, start, len, text, caret);
            self.emit(ic, Reply::Edit(edit));
        }
        Ok(())
    }
    fn handle_preedit_done(
        &mut self,
        _: &mut Protocol,
        _: u16,
        ic: u16,
    ) -> Result<(), ClientError> {
        if self.context == Some(ic) && !self.preedit.is_empty() {
            self.preedit.clear();
            self.emit(
                ic,
                Reply::Edit(ImeEvent::Preedit {
                    text: String::new(),
                    cursor: None,
                }),
            );
        }
        Ok(())
    }
}

#[test]
fn incremental_preedit_uses_character_ranges_and_byte_caret() {
    let mut text = "你a好".to_string();
    assert_eq!(
        replace(&mut text, 1, 1, "🙂", 2),
        ImeEvent::Preedit {
            text: "你🙂好".into(),
            cursor: Some((7, 7))
        }
    );
    replace(&mut text, 1, 2, "", 1);
    assert_eq!(text, "你");
}
