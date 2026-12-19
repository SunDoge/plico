//! XDND 3–5. As in winit-x11/data_transfer.rs, hover negotiates a type
//! before a drop. Only acknowledge success after the application consumes it.
use super::*;
use plico_renderer::{
    DropAcceptance, DropAction, DropData, DropFormat, NativeDragEvent as Drag, NativeDragOffer,
    NativeDrop,
};
use plico_window::drag::{decode, format};
use window::Atoms;
use x11rb::protocol::Event;

const LIMIT: usize = 64 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(5);

pub(super) fn send(c: &XCBConnection, to: Window, kind: Atom, data: [u32; 5]) {
    let _ = c.send_event(
        false,
        to,
        EventMask::NO_EVENT,
        ClientMessageEvent::new(32, to, kind, data),
    );
}

impl Atoms {
    pub fn action(&self, value: Atom) -> Option<DropAction> {
        [DropAction::Copy, DropAction::Move, DropAction::Link]
            .into_iter()
            .find(|&a| self.atom(a) == value)
    }
    pub fn atom(&self, action: DropAction) -> Atom {
        match action {
            DropAction::Copy => self.XdndActionCopy,
            DropAction::Move => self.XdndActionMove,
            DropAction::Link => self.XdndActionLink,
        }
    }
}

fn atoms(c: &XCBConnection, window: Window, property: Atom) -> Vec<Atom> {
    c.get_property(false, window, property, AtomEnum::ATOM, 0, 128)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|r| r.value32().map(Iterator::collect))
        .unwrap_or_default()
}

pub(super) struct Incoming {
    source: Window,
    version: u32,
    offer: NativeDragOffer,
    types: Vec<(Atom, String, DropFormat)>,
    allowed: Vec<DropAction>,
    selected: Option<DropAction>,
    pending: Vec<usize>,
    values: Vec<DropData>,
    incr: Option<Vec<u8>>,
    bytes: usize,
    time: u32,
    deadline: Option<Instant>,
}

impl Incoming {
    fn enter(c: &XCBConnection, a: &Atoms, id: i64, [source, flags, x, y, z]: [u32; 5]) -> Self {
        let ids = if flags & 1 != 0 {
            atoms(c, source, a.XdndTypeList)
        } else {
            vec![x, y, z]
        };
        let mut formats = Vec::new();
        let types = ids
            .into_iter()
            .filter(|&v| v != 0)
            .filter_map(|v| {
                let name = if v == a.UTF8_STRING {
                    "text/plain;charset=utf-8".to_owned()
                } else {
                    String::from_utf8(c.get_atom_name(v).ok()?.reply().ok()?.name).ok()?
                };
                let kind = format(&name)?;
                if !formats.contains(&kind) {
                    formats.push(kind);
                }
                Some((v, name, kind))
            })
            .collect();
        let allowed = atoms(c, source, a.XdndActionList)
            .into_iter()
            .filter_map(|op| a.action(op))
            .collect();
        Self {
            source,
            version: flags >> 24,
            offer: NativeDragOffer {
                id,
                formats,
                position: None,
                proposed_action: None,
            },
            types,
            allowed,
            selected: None,
            pending: vec![],
            values: vec![],
            incr: None,
            bytes: 0,
            time: 0,
            deadline: None,
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.deadline
    }

    fn next(&mut self, c: &XCBConnection, id: Window, a: &Atoms) -> bool {
        let Some(&index) = self.pending.last() else {
            return false;
        };
        self.deadline = Some(Instant::now() + TIMEOUT);
        c.convert_selection(
            id,
            a.XdndSelection,
            self.types[index].0,
            a._PLICO_DROP,
            self.time,
        )
        .is_ok()
    }

    fn receive(
        &mut self,
        c: &XCBConnection,
        id: Window,
        a: &Atoms,
        events: &mut WindowEvents,
    ) -> Option<()> {
        let &(atom, ref mime, kind) = self.types.get(*self.pending.last()?)?;
        let r = c
            .get_property(
                true,
                id,
                a._PLICO_DROP,
                AtomEnum::ANY,
                0,
                (LIMIT / 4) as u32,
            )
            .ok()?
            .reply()
            .ok()?;
        if r.type_ == a.INCR && self.incr.is_none() {
            self.incr = Some(Vec::new());
            return Some(());
        }
        if r.type_ != atom
            || r.format != 8
            || r.bytes_after != 0
            || r.value.len() > LIMIT - self.bytes
        {
            return None;
        }
        self.bytes += r.value.len();
        if let Some(data) = self.incr.as_mut()
            && !r.value.is_empty()
        {
            data.extend(r.value);
            self.deadline = Some(Instant::now() + TIMEOUT);
            return Some(());
        }
        self.values
            .push(decode(kind, mime, self.incr.take().unwrap_or(r.value))?);
        self.pending.pop();
        if self.pending.is_empty() {
            self.deadline = None;
            events.push(UiEvent::NativeDrag(Drag::Drop {
                id: self.offer.id,
                drop: Some(NativeDrop {
                    action: self.selected,
                    data: std::mem::take(&mut self.values),
                }),
            }));
        } else if !self.next(c, id, a) {
            return None;
        }
        Some(())
    }

    fn finish(&self, c: &XCBConnection, id: Window, a: &Atoms, success: bool) {
        let action = self
            .selected
            .filter(|_| success && self.version >= 5)
            .map_or(0, |v| a.atom(v));
        send(
            c,
            self.source,
            a.XdndFinished,
            [id, u32::from(action != 0), action, 0, 0],
        );
    }
}

impl Client {
    pub fn cancel_drop(&mut self, a: &Atoms) {
        if let Some(d) = self.incoming.take() {
            let event = if d.deadline.is_some() {
                d.finish(&self.surface.conn, self.surface.id.get(), a, false);
                Drag::Drop {
                    id: d.offer.id,
                    drop: None,
                }
            } else {
                Drag::Leave(d.offer.id)
            };
            self.events.push(UiEvent::NativeDrag(event));
        }
    }
}

pub(super) fn respond(
    c: &XCBConnection,
    id: Window,
    a: &Atoms,
    incoming: &mut Option<Incoming>,
    offer: i64,
    dropped: bool,
    acceptance: DropAcceptance,
) -> bool {
    let Some(d) = incoming.as_mut().filter(|d| d.offer.id == offer) else {
        return false;
    };
    let choices = acceptance
        .formats
        .iter()
        .filter_map(|f| d.types.iter().position(|(_, _, kind)| kind == f))
        .collect::<Vec<_>>();
    d.selected = acceptance.actions.into_iter().find(|op| {
        (!choices.is_empty())
            && (d.offer.proposed_action == Some(*op)
                || d.allowed.contains(op)
                || *op == DropAction::Copy)
    });
    if !dropped {
        send(
            c,
            d.source,
            a.XdndStatus,
            [
                id,
                2 | u32::from(d.selected.is_some()),
                0,
                0,
                d.selected.map_or(0, |op| a.atom(op)),
            ],
        );
        return true;
    }
    if !c
        .get_selection_owner(a.XdndSelection)
        .ok()
        .and_then(|v| v.reply().ok())
        .is_some_and(|r| r.owner == d.source)
    {
        return false;
    }
    d.pending = choices.into_iter().rev().collect();
    d.selected.is_some() && d.next(c, id, a)
}

pub(super) fn acknowledge(
    c: &XCBConnection,
    id: Window,
    a: &Atoms,
    incoming: &mut Option<Incoming>,
    offer: i64,
    success: bool,
) {
    if let Some(d) = incoming.take_if(|d| d.offer.id == offer) {
        d.finish(c, id, a, success);
    }
}

impl X11Loop {
    pub fn incoming_event(&mut self, event: &Event) {
        let a = &self.atoms;
        let c = self.conn.as_ref();
        let xid = match event {
            Event::ClientMessage(e) if e.format == 32 => e.window,
            Event::SelectionNotify(e) if e.selection == a.XdndSelection => e.requestor,
            Event::PropertyNotify(e)
                if e.atom == a._PLICO_DROP && e.state == Property::NEW_VALUE =>
            {
                e.window
            }
            _ => return,
        };
        let Some(w) = self
            .windows
            .values_mut()
            .find(|w| w.surface.id.get() == xid)
        else {
            return;
        };
        if let Event::ClientMessage(e) = event {
            let data = e.data.as_data32();
            if e.type_ == a.XdndEnter {
                w.cancel_drop(a);
                if data[1] >> 24 >= 3 && data[0] != 0 {
                    self.offer_id = self.offer_id.wrapping_add(1);
                    w.incoming = Some(Incoming::enter(c, a, self.offer_id, data));
                }
                return;
            }
            let Some(d) = w.incoming.as_mut().filter(|d| d.source == data[0]) else {
                return;
            };
            if e.type_ == a.XdndLeave {
                w.cancel_drop(a);
                return;
            }
            if d.deadline.is_some() {
                return;
            }
            if e.type_ == a.XdndPosition {
                let packed = data[2];
                if let Some(r) = c
                    .translate_coordinates(
                        c.setup().roots[self.screen].root,
                        xid,
                        (packed >> 16) as i16,
                        packed as i16,
                    )
                    .ok()
                    .and_then(|v| v.reply().ok())
                {
                    let scale = w.surface.scale;
                    d.offer.position =
                        Some([f64::from(r.dst_x) / scale, f64::from(r.dst_y) / scale]);
                }
                d.offer.proposed_action = a.action(data[4]);
                w.events
                    .push(UiEvent::NativeDrag(Drag::Hover(d.offer.clone())));
            } else if e.type_ == a.XdndDrop {
                d.time = data[2];
                d.deadline = Some(Instant::now() + TIMEOUT);
                w.events
                    .push(UiEvent::NativeDrag(Drag::RequestDrop(d.offer.clone())));
            }
            return;
        }
        let Some(d) = w.incoming.as_mut().filter(|d| !d.pending.is_empty()) else {
            return;
        };
        let valid = match event {
            Event::SelectionNotify(e)
                if d.incr.is_none() && e.target == d.types[*d.pending.last().unwrap()].0 =>
            {
                e.property == a._PLICO_DROP
            }
            Event::PropertyNotify(_) if d.incr.is_some() => true,
            _ => return,
        };
        if !valid || d.receive(c, xid, a, &mut w.events).is_none() {
            w.cancel_drop(a);
        }
    }
}
