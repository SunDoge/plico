//! XDND source. The pointer grab belongs only to the tracking phase. The
//! selection survives release until XdndFinished or the transfer deadline.
use super::*;
use drag::send;
use plico_renderer::{
    DropAction, NativeDragEvent, NativeDragOutcome as Outcome, NativeDragRequest,
};
use std::sync::mpsc;
use window::Atoms;
use x11rb::protocol::Event;

struct Target {
    window: Window,
    version: u32,
    accepted: Option<DropAction>,
}
pub(super) struct Outgoing {
    source: Window,
    request: NativeDragRequest,
    formats: Vec<(Atom, String)>,
    target: Option<Target>,
    pub deadline: Option<Instant>,
    pending: Option<(SelectionRequestEvent, mpsc::Receiver<Option<Vec<u8>>>)>,
    sent: bool,
}

fn target(c: &XCBConnection, root: Window, a: &Atoms, x: i16, y: i16) -> Option<Target> {
    let mut window = root;
    // Reparenting WMs put a frame between the root and the application.
    for _ in 0..32 {
        window = c
            .translate_coordinates(root, window, x, y)
            .ok()?
            .reply()
            .ok()?
            .child;
        if window == 0 {
            break;
        }
        let reply = c
            .get_property(false, window, a.XdndAware, AtomEnum::ATOM, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        if let Some(version) = reply
            .value32()
            .and_then(|mut i| i.next())
            .filter(|v| *v >= 3)
        {
            return Some(Target {
                window,
                version: version.min(5),
                accepted: None,
            });
        }
    }
    None
}
impl Outgoing {
    fn motion(&mut self, c: &XCBConnection, a: &Atoms, root: Window, x: i16, y: i16, time: u32) {
        let next = target(c, root, a, x, y);
        if self.target.as_ref().map(|t| t.window) != next.as_ref().map(|t| t.window) {
            if let Some(old) = self.target.take() {
                send(c, old.window, a.XdndLeave, [self.source, 0, 0, 0, 0]);
            }
            if let Some(t) = &next {
                let mut enter = [
                    self.source,
                    (t.version << 24) | u32::from(self.formats.len() > 3),
                    0,
                    0,
                    0,
                ];
                for (field, (atom, _)) in enter[2..].iter_mut().zip(&self.formats) {
                    *field = *atom;
                }
                send(c, t.window, a.XdndEnter, enter);
            }
            self.target = next;
        }
        if let Some(t) = &self.target {
            let xy = ((x as u16 as u32) << 16) | y as u16 as u32;
            send(
                c,
                t.window,
                a.XdndPosition,
                [self.source, 0, xy, time, a.atom(self.request.actions[0])],
            );
        }
    }
    fn notify(c: &XCBConnection, r: SelectionRequestEvent, property: Atom) {
        let reply = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: r.time,
            requestor: r.requestor,
            selection: r.selection,
            target: r.target,
            property,
        };
        let _ = c.send_event(false, r.requestor, EventMask::NO_EVENT, reply);
    }
    fn read(
        &mut self,
        c: &XCBConnection,
        a: &Atoms,
        mut r: SelectionRequestEvent,
        wake: WakeCallback,
    ) {
        if r.property == 0 {
            r.property = r.target;
        }
        if r.target == a.TARGETS {
            let targets = self
                .formats
                .iter()
                .map(|(atom, _)| *atom)
                .chain([a.TARGETS])
                .collect::<Vec<_>>();
            if c.change_property32(
                PropMode::REPLACE,
                r.requestor,
                r.property,
                AtomEnum::ATOM,
                &targets,
            )
            .is_ok()
            {
                Self::notify(c, r, r.property);
                return;
            }
        } else if self.pending.is_none()
            && let Some((_, mime)) = self.formats.iter().find(|(atom, _)| *atom == r.target)
        {
            let data = self.request.data.clone();
            let mime = mime.clone();
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new()
                .name("x11-drag".into())
                .spawn(move || {
                    let _ = tx.send(
                        data.read(&mime)
                            .ok()
                            .filter(|b| b.len() <= 64 * 1024 * 1024),
                    );
                    wake();
                })
                .is_ok()
            {
                self.pending = Some((r, rx));
                return;
            }
        }
        Self::notify(c, r, 0);
    }
    fn poll(&mut self, c: &XCBConnection) {
        let Some((r, rx)) = &self.pending else { return };
        let data = match rx.try_recv() {
            Ok(bytes) => bytes,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => None,
        };
        let r = *r;
        self.pending = None;
        let success = data.is_some_and(|bytes| {
            // Each X request stays below the core protocol limit.
            let mut mode = PropMode::REPLACE;
            for part in bytes
                .chunks(192 * 1024)
                .chain(std::iter::once(&[][..]).filter(|_| bytes.is_empty()))
            {
                if c.change_property8(mode, r.requestor, r.property, r.target, part)
                    .is_err()
                {
                    return false;
                }
                mode = PropMode::APPEND;
            }
            true
        });
        self.sent |= success;
        Self::notify(c, r, if success { r.property } else { 0 });
    }
}
impl X11Loop {
    pub(super) fn start_drag(&mut self, key: Key, request: NativeDragRequest) {
        let w = self.windows.get_mut(&key).unwrap();
        let source = w.surface.id.get();
        let c = self.conn.as_ref();
        let a = &self.atoms;
        let formats = request
            .data
            .formats()
            .into_iter()
            .filter(|s| plico_window::drag::format(s).is_some())
            .filter_map(|s| {
                let atom = c.intern_atom(false, s.as_bytes()).ok()?.reply().ok()?.atom;
                Some((atom, s.to_string()))
            })
            .collect::<Vec<_>>();
        let mask = EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
        if self.outgoing.is_some()
            || w.buttons & 1 == 0
            || request.actions.is_empty()
            || formats.is_empty()
            || !c
                .grab_pointer(
                    false,
                    source,
                    mask,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                    0u32,
                    0u32,
                    0u32,
                )
                .ok()
                .and_then(|r| r.reply().ok())
                .is_some_and(|r| r.status == GrabStatus::SUCCESS)
        {
            w.events
                .push(UiEvent::NativeDrag(NativeDragEvent::Finished {
                    id: request.id,
                    outcome: Outcome::Failed(
                        "No active X11 pointer grab or compatible drag format".into(),
                    ),
                }));
            return;
        }
        let actions = request
            .actions
            .iter()
            .map(|&op| a.atom(op))
            .collect::<Vec<_>>();
        let types = formats.iter().map(|(atom, _)| *atom).collect::<Vec<_>>();
        for (name, data) in [(a.XdndTypeList, types), (a.XdndActionList, actions)] {
            let _ = c.change_property32(PropMode::REPLACE, source, name, AtomEnum::ATOM, &data);
        }
        let _ = c.set_selection_owner(source, a.XdndSelection, 0u32);
        let mut drag = Outgoing {
            source,
            request,
            formats,
            target: None,
            deadline: None,
            pending: None,
            sent: false,
        };
        let [x, y] = w.pointer;
        drag.motion(
            c,
            a,
            c.setup().roots[self.screen].root,
            x as i16,
            y as i16,
            0,
        );
        self.outgoing = Some(drag);
    }
    pub(super) fn finish_drag(&mut self, result: Outcome) {
        let Some(d) = self.outgoing.take() else {
            return;
        };
        let a = &self.atoms;
        let c = self.conn.as_ref();
        if d.deadline.is_none() {
            let _ = c.ungrab_pointer(0u32);
            if let Some(t) = d.target {
                send(c, t.window, a.XdndLeave, [d.source, 0, 0, 0, 0]);
            }
        }
        if let Some((r, _)) = d.pending {
            Outgoing::notify(c, r, 0);
        }
        if c.get_selection_owner(a.XdndSelection)
            .ok()
            .and_then(|r| r.reply().ok())
            .is_some_and(|r| r.owner == d.source)
        {
            let _ = c.set_selection_owner(0u32, a.XdndSelection, 0u32);
        }
        if let Some(w) = self
            .windows
            .values_mut()
            .find(|w| w.surface.id.get() == d.source)
        {
            w.events
                .push(UiEvent::NativeDrag(NativeDragEvent::Finished {
                    id: d.request.id,
                    outcome: result,
                }));
        }
    }
    pub(super) fn poll_drag(&mut self) {
        if let Some(d) = &mut self.outgoing {
            d.poll(&self.conn);
            if d.deadline.is_some_and(|at| Instant::now() >= at) {
                self.finish_drag(Outcome::Failed("X11 drop timed out".into()));
            }
        }
    }
    pub(super) fn cancel_drag(&mut self, key: Key) {
        if let Some(d) = &self.outgoing
            && self
                .windows
                .get(&key)
                .is_some_and(|w| w.surface.id.get() == d.source)
        {
            self.finish_drag(Outcome::Canceled);
        }
    }
    pub(super) fn drag_event(&mut self, event: &Event) {
        let Some(d) = self.outgoing.as_mut() else {
            return;
        };
        let c = self.conn.as_ref();
        let a = &self.atoms;
        match event {
            Event::MotionNotify(e) if e.event == d.source && d.deadline.is_none() => d.motion(
                c,
                a,
                c.setup().roots[self.screen].root,
                e.root_x,
                e.root_y,
                e.time,
            ),
            Event::KeyPress(e) if e.detail == 9 && d.deadline.is_none() => {
                self.finish_drag(Outcome::Canceled)
            }
            Event::ButtonRelease(e)
                if e.event == d.source && e.detail == 1 && d.deadline.is_none() =>
            {
                if let Some(t) = &d.target
                    && t.accepted.is_some()
                {
                    let _ = c.ungrab_pointer(e.time);
                    d.deadline = Some(Instant::now() + Duration::from_secs(5));
                    send(c, t.window, a.XdndDrop, [d.source, 0, e.time, 0, 0]);
                } else {
                    self.finish_drag(Outcome::Canceled);
                }
            }
            Event::SelectionClear(e) if e.selection == a.XdndSelection && e.owner == d.source => {
                self.finish_drag(Outcome::Canceled)
            }
            Event::SelectionRequest(e) if e.selection == a.XdndSelection && e.owner == d.source => {
                d.read(c, a, *e, self.wake.clone())
            }
            Event::ClientMessage(e) if e.window == d.source && e.format == 32 => {
                let data = e.data.as_data32();
                let Some(t) = d.target.as_mut().filter(|t| t.window == data[0]) else {
                    return;
                };
                if e.type_ == a.XdndStatus && d.deadline.is_none() {
                    t.accepted = a
                        .action(data[4])
                        .filter(|op| data[1] & 1 != 0 && d.request.actions.contains(op));
                } else if e.type_ == a.XdndFinished && d.deadline.is_some() {
                    let action = if t.version < 5 {
                        t.accepted
                    } else {
                        a.action(data[2])
                            .filter(|op| data[1] & 1 != 0 && d.request.actions.contains(op))
                    };
                    let outcome = if action.is_some() && d.sent {
                        Outcome::Dropped(action)
                    } else {
                        Outcome::Canceled
                    };
                    self.finish_drag(outcome);
                }
            }
            _ => {}
        }
    }
}
