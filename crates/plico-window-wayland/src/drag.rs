//! wl_data_device negotiation. Only fetch data after a target accepts a drop.
mod icon;
use super::*;
use data_device::{Device as DataDevice, Offer};
use plico_renderer::{
    DropAcceptance, DropAction, DropData, DropFormat, NativeDragEvent as Event, NativeDragOffer,
    NativeDragOutcome as Outcome, NativeDragRequest, NativeDrop, transfer,
};
use sctk::data_device_manager::{
    DataDeviceManagerState, WritePipe,
    data_source::{DataSourceHandler, DragSource},
};
use transfer::mime::text_offer;

use sctk::reexports::calloop::channel;
use std::{rc::Rc, sync::mpsc};
use wayland_client::{
    Proxy, QueueHandle,
    protocol::{
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::DndAction as Action,
        wl_data_offer::WlDataOffer,
        wl_data_source::WlDataSource,
    },
};
type Queue = QueueHandle<State>;
const UTF8: &str = "text/plain;charset=utf-8";
pub(super) struct Transfer {
    seat_id: u32,
    pub manager: Option<Rc<DataDeviceManagerState>>,
    pub device: Option<Rc<DataDevice>>,
    incoming: Option<Incoming>,
    dropped: Vec<Incoming>,
    pending: Vec<Pending>,
    acknowledgments: Vec<DropAcknowledgment>,
    outgoing: Option<Outgoing>,
}
struct Incoming {
    key: Key,
    serial: u32,
    position: [f64; 2],
    offer: Rc<Offer>,
}

struct DropAcknowledgment {
    key: Key,
    id: i64,
    offer: Rc<Offer>,
}
struct Outgoing {
    owner: Key,
    request: NativeDragRequest,
    source: DragSource,
    _icon: Option<icon::Icon>,
    action: Option<DropAction>,
    provider: Option<Provider>,
    writes: Vec<pipe::Send>,
    send_failed: bool,
}

struct Provider {
    jobs: mpsc::SyncSender<(u64, String)>,
    listener: sctk::reexports::calloop::RegistrationToken,
    next: u64,
    pipes: HashMap<u64, WritePipe>,
}

impl Outgoing {
    // Materialize lazy representations off the event loop. A stalled target
    // must not block another request or keep a writer thread alive forever.
    fn send(&mut self, handle: &LoopHandle<'static, State>, mime: String, pipe: WritePipe) {
        if self.provider.is_none() {
            let (results, ready) = channel::sync_channel::<(u64, Option<Vec<u8>>)>(1);
            let source = self.source.inner().clone();
            let Ok(listener) = handle.insert_source(ready, move |event, _, state| {
                if let channel::Event::Msg((id, bytes)) = event
                    && let Some(drag) = state
                        .devices
                        .iter_mut()
                        .filter_map(|device| device.drag.outgoing.as_mut())
                        .find(|drag| drag.source.inner() == &source)
                    && let Some(provider) = &mut drag.provider
                    && let Some(pipe) = provider.pipes.remove(&id)
                {
                    drag.writes.retain(|write| {
                        let active = write.is_active();
                        drag.send_failed |= !active && !write.succeeded();
                        active
                    });
                    if let Some(write) = bytes
                        .and_then(|bytes| pipe::start_send(&state.handle, pipe, Rc::new(bytes)))
                    {
                        drag.writes.push(write);
                    } else {
                        drag.send_failed = true;
                    }
                }
            }) else {
                self.send_failed = true;
                return;
            };
            let (jobs, queue) = mpsc::sync_channel::<(u64, String)>(8);
            let data = self.request.data.clone();
            if std::thread::Builder::new()
                .name("wayland-drag".into())
                .spawn(move || {
                    for (id, mime) in queue {
                        let name = if mime == UTF8 {
                            data.preferred(&[UTF8, transfer::TEXT]).unwrap_or(UTF8)
                        } else {
                            &mime
                        };
                        if results.send((id, data.read(name).ok())).is_err() {
                            break;
                        }
                    }
                })
                .is_err()
            {
                handle.remove(listener);
                self.send_failed = true;
                return;
            }
            self.provider = Some(Provider {
                jobs,
                listener,
                next: 0,
                pipes: HashMap::new(),
            });
        }
        if let Some(provider) = &mut self.provider
            && provider.jobs.try_send((provider.next, mime)).is_ok()
        {
            provider.pipes.insert(provider.next, pipe);
            provider.next += 1;
        } else {
            self.send_failed = true;
        }
    }

    fn outcome(&self, canceled: bool) -> Outcome {
        if canceled {
            Outcome::Canceled
        } else if self.action == Some(DropAction::Move)
            && (self.send_failed
                || self.writes.iter().any(|write| !write.succeeded())
                || self
                    .provider
                    .as_ref()
                    .is_some_and(|provider| !provider.pipes.is_empty()))
        {
            Outcome::Failed("Wayland move did not finish sending its data".into())
        } else {
            Outcome::Dropped(self.action)
        }
    }

    fn stop_io(&mut self, handle: &LoopHandle<'static, State>) {
        if let Some(provider) = self.provider.take() {
            handle.remove(provider.listener);
        }
        for write in self.writes.drain(..) {
            write.cancel(handle);
        }
    }
}
fn format(mime: &str) -> Option<DropFormat> {
    if let Some((kind, _)) = text_offer(mime) {
        return Some(if kind == transfer::TEXT {
            DropFormat::Text
        } else {
            DropFormat::Html
        });
    }
    match mime.split(';').next()? {
        transfer::URI_LIST => Some(DropFormat::UriList),
        transfer::PNG => Some(DropFormat::Png),
        _ => None,
    }
}
fn action(a: Action) -> Option<DropAction> {
    match a {
        Action::Copy => Some(DropAction::Copy),
        Action::Move => Some(DropAction::Move),
        _ => None,
    }
}
fn actions(a: &[DropAction]) -> (Action, Action) {
    let mut allowed = Action::empty();
    let mut preferred = allowed;
    for op in a {
        allowed |= match op {
            DropAction::Copy => Action::Copy,
            DropAction::Move => Action::Move,
            DropAction::Link => continue,
        };
        if preferred.is_empty() {
            preferred = allowed;
        }
    }
    (allowed, preferred)
}
fn decode(f: DropFormat, mime: &str, bytes: Vec<u8>) -> Option<DropData> {
    if f == DropFormat::Png {
        return Some(DropData::Png(bytes.into()));
    }
    Some(match f {
        DropFormat::Text => DropData::Text(text_offer(mime)?.1.decode(bytes)?.into()),
        DropFormat::Html => DropData::Html(text_offer(mime)?.1.decode(bytes)?.into()),
        DropFormat::UriList => DropData::Uris(
            String::from_utf8(bytes)
                .ok()?
                .lines()
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .map(String::from)
                .collect(),
        ),
        _ => return None,
    })
}
// Offer serials need only be unique within their seat.
fn offer_id(seat: u32, serial: u32) -> i64 {
    (i64::from(seat) << 32) | i64::from(serial)
}
impl Transfer {
    fn matches(&self, device: &WlDataDevice) -> bool {
        self.device.as_ref().is_some_and(|d| &d.proxy == device)
    }

    pub fn new(globals: &wayland_client::globals::GlobalList, qh: &Queue, seat_id: u32) -> Self {
        Self {
            seat_id,
            manager: DataDeviceManagerState::bind(globals, qh).ok().map(Rc::new),
            device: None,
            incoming: None,
            dropped: Vec::new(),
            pending: Vec::new(),
            acknowledgments: Vec::new(),
            outgoing: None,
        }
    }
    pub fn detach(&mut self, windows: &mut Windows, handle: &LoopHandle<'static, State>) {
        self.cancel(windows, handle, None);
        self.device = None;
    }

    pub fn remove(&mut self, key: Key, windows: &mut Windows, handle: &LoopHandle<'static, State>) {
        self.cancel(windows, handle, Some(key));
    }

    fn cancel(
        &mut self,
        windows: &mut Windows,
        handle: &LoopHandle<'static, State>,
        only_window: Option<Key>,
    ) {
        let matches = |key| only_window.is_none_or(|target| target == key);
        for acknowledgment in self
            .acknowledgments
            .extract_if(.., |drop| matches(drop.key))
        {
            if let Some(window) = windows.get_mut(&acknowledgment.key) {
                for packet in &mut window.events.0 {
                    if let UiEvent::NativeDrag(Event::Drop { id, drop }) = &mut packet.event
                        && *id == acknowledgment.id
                    {
                        *drop = None;
                    }
                }
            }
        }
        if let Some(incoming) = self.incoming.take_if(|offer| matches(offer.key))
            && let Some(window) = windows.get_mut(&incoming.key)
        {
            window
                .input_from(self.seat_id)
                .push(UiEvent::NativeDrag(Event::Leave(offer_id(
                    self.seat_id,
                    incoming.serial,
                ))));
        }
        let dropped = self
            .dropped
            .extract_if(.., |offer| matches(offer.key))
            .map(|offer| (offer.key, offer_id(self.seat_id, offer.serial)));
        let reading = self
            .pending
            .extract_if(.., |pending| matches(pending.key))
            .map(|pending| {
                for reader in pending.readers {
                    reader.cancel(handle);
                }
                (pending.key, pending.id)
            });
        for (key, id) in dropped.chain(reading) {
            if let Some(window) = windows.get_mut(&key) {
                window
                    .input_from(self.seat_id)
                    .push(UiEvent::NativeDrag(Event::Drop { id, drop: None }));
            }
        }
        if let Some(mut o) = self.outgoing.take_if(|outgoing| matches(outgoing.owner)) {
            o.stop_io(handle);
            if let Some(window) = windows.get_mut(&o.owner) {
                window
                    .input_from(self.seat_id)
                    .push(UiEvent::NativeDrag(Event::Finished {
                        id: o.request.id,
                        outcome: Outcome::Canceled,
                    }));
            }
        }
    }
    fn start(
        &mut self,
        key: Key,
        window: &mut Toplevel,
        qh: &Queue,
        serial: Option<u32>,
        request: NativeDragRequest,
        icon: Option<icon::Icon>,
    ) {
        let (allowed, _) = actions(&request.actions);
        let mut formats = request
            .data
            .formats()
            .into_iter()
            .filter(|m| format(m).is_some())
            .collect::<Vec<_>>();
        // GTK interprets unqualified text/plain in the receiver's locale.
        // Keep the plain alias for clients that only understand that spelling.
        if formats.contains(&transfer::TEXT) && !formats.contains(&UTF8) {
            formats.insert(0, UTF8);
        }
        if let (Some(manager), Some(device), Some(serial), None) =
            (&self.manager, &self.device, serial, &self.outgoing)
            && !allowed.is_empty()
            && !formats.is_empty()
            && device.proxy.version() >= 3
        {
            let source = manager.create_drag_and_drop_source(qh, formats, allowed);
            device.proxy.start_drag(
                Some(source.inner()),
                window.surface.role.wl_surface(),
                icon.as_ref().map(|i| &i.0),
                serial,
            );
            if let Some(i) = &icon {
                i.0.commit();
            }
            self.outgoing = Some(Outgoing {
                owner: key,
                _icon: icon,
                source,
                request,
                action: None,
                provider: None,
                writes: Vec::new(),
                send_failed: false,
            });
        } else {
            window
                .input_from(self.seat_id)
                .push(UiEvent::NativeDrag(Event::Finished {
                    id: request.id,
                    outcome: Outcome::Failed(
                        "No compatible Wayland drag or active input grab".into(),
                    ),
                }));
        }
    }
    pub fn respond(
        &mut self,
        handle: &LoopHandle<'static, State>,
        window: &mut Toplevel,
        id: i64,
        dropped: bool,
        accept: DropAcceptance,
    ) {
        let key = window.metrics.window_key;
        let matches =
            |offer: &Incoming| offer.key == key && offer_id(self.seat_id, offer.serial) == id;
        let dropped_offer;
        let incoming = if dropped {
            let Some(index) = self.dropped.iter().position(matches) else {
                return;
            };
            dropped_offer = self.dropped.swap_remove(index);
            &dropped_offer
        } else {
            let Some(hover) = self.incoming.as_ref().filter(|offer| matches(offer)) else {
                return;
            };
            hover
        };
        let offer = &incoming.offer;
        let (allowed, preferred) = actions(&accept.actions);
        let types = offer.with_mime_types(|ms| {
            accept
                .formats
                .iter()
                .filter_map(|&f| {
                    let mime = ms
                        .iter()
                        .filter(|m| format(m) == Some(f))
                        .min_by_key(|m| text_offer(m).map(|(_, encoding)| encoding))?;
                    Some((f, mime.clone()))
                })
                .collect::<Vec<_>>()
        });
        if !dropped {
            let mime = types
                .first()
                .filter(|_| !allowed.is_empty())
                .map(|(_, m)| m.clone());
            offer.accept(incoming.serial, mime, allowed, preferred);
            return;
        }
        let selected = offer.action();
        let seat_id = self.seat_id;
        let mut pending = Pending {
            key,
            id,
            offer: offer.clone(),
            reads: 0,
            readers: Vec::new(),
            values: vec![None; types.len()],
            selected: action(selected),
        };
        let used = Rc::new(std::cell::Cell::new(0));
        if allowed.intersects(selected) {
            for (i, (fmt, mime)) in types.into_iter().enumerate() {
                let Ok(pipe) = pending.offer.receive(mime.clone()) else {
                    continue;
                };
                if let Some(reader) = pipe::receive(
                    handle,
                    pipe,
                    used.clone(),
                    Box::new(move |state, bytes| {
                        let Some(seat) = state.devices.iter_mut().find(|seat| seat.id == seat_id)
                        else {
                            return;
                        };
                        let transfer = &mut seat.drag;
                        let Some(index) =
                            transfer.pending.iter().position(|pending| pending.id == id)
                        else {
                            return;
                        };
                        let pending = &mut transfer.pending[index];
                        pending.values[i] = bytes.and_then(|bytes| decode(fmt, &mime, bytes));
                        pending.reads -= 1;
                        if pending.reads == 0 {
                            let pending = transfer.pending.swap_remove(index);
                            let window = state.windows.get_mut(&pending.key);
                            pending.deliver(window, transfer);
                        }
                    }),
                ) {
                    pending.reads += 1;
                    pending.readers.push(reader);
                }
            }
        }
        if pending.reads == 0 {
            pending.deliver(Some(window), self);
        } else {
            self.pending.push(pending);
        }
    }

    pub fn acknowledge(&mut self, key: Key, id: i64, handled: bool) {
        if let Some(index) = self
            .acknowledgments
            .iter()
            .position(|drop| drop.key == key && drop.id == id)
        {
            let drop = self.acknowledgments.swap_remove(index);
            if handled {
                drop.offer.finish();
            }
        }
    }
}
struct Pending {
    key: Key,
    id: i64,
    offer: Rc<Offer>,
    reads: usize,
    readers: Vec<pipe::Receive>,
    values: Vec<Option<DropData>>,
    selected: Option<DropAction>,
}
// A successful finish can authorize a Move source to delete its original.
// Never acknowledge a partial transfer, including a failed pipe registration.
fn complete_data(values: Vec<Option<DropData>>) -> Option<Vec<DropData>> {
    values
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .filter(|v| !v.is_empty())
}
impl Pending {
    fn deliver(self, window: Option<&mut Toplevel>, transfer: &mut Transfer) {
        if let Some(window) = window {
            let drop = complete_data(self.values).map(|data| {
                transfer.acknowledgments.push(DropAcknowledgment {
                    key: self.key,
                    id: self.id,
                    offer: self.offer.clone(),
                });
                NativeDrop {
                    data,
                    action: self.selected,
                }
            });
            window
                .input_from(transfer.seat_id)
                .push(UiEvent::NativeDrag(Event::Drop { id: self.id, drop }));
        }
    }
}
impl State {
    pub(super) fn drag_action_changed(&mut self, offer: &WlDataOffer) {
        // Changing the action does not require pointer motion. Only the
        // live hover may be updated; drops retain their own transfer state.
        if let Some(index) = self.devices.iter().position(|seat| {
            seat.drag
                .incoming
                .as_ref()
                .is_some_and(|incoming| incoming.offer.matches(offer))
        }) {
            self.drag_event(index, false);
        }
    }

    pub(super) fn handle_data_device(
        &mut self,
        device: &WlDataDevice,
        event: wl_data_device::Event,
    ) {
        let Some(index) = self.devices.iter().position(|d| d.drag.matches(device)) else {
            if let wl_data_device::Event::DataOffer { id } = event {
                id.destroy();
            }
            return;
        };
        let data_device = self.devices[index].drag.device.as_ref().unwrap().clone();
        use wl_data_device::Event::*;
        match event {
            DataOffer { id } => data_device.add_offer(id),
            Selection { id } => {
                data_device.update_selection(id);
                self.devices[index].clipboard.selection_changed();
            }
            Enter {
                serial,
                surface,
                x,
                y,
                id,
            } => {
                self.leave_drag(index);
                let offer = id.and_then(|id| data_device.take_offer(&id));
                if let Some(key) = self.owner(&surface)
                    && let Some(offer) = offer
                {
                    self.devices[index].drag.incoming = Some(Incoming {
                        key,
                        serial,
                        position: [x, y],
                        offer,
                    });
                    self.drag_event(index, false);
                }
            }
            Motion { x, y, .. } => {
                if let Some(offer) = &mut self.devices[index].drag.incoming {
                    offer.position = [x, y];
                    self.drag_event(index, false);
                }
            }
            Drop => self.drag_event(index, true),
            Leave => self.leave_drag(index),
            _ => {}
        }
    }

    fn leave_drag(&mut self, index: usize) {
        let device = &mut self.devices[index];
        if let Some(offer) = device.drag.incoming.take()
            && let Some(window) = self.windows.get_mut(&offer.key)
        {
            window
                .input_from(device.id)
                .push(UiEvent::NativeDrag(Event::Leave(offer_id(
                    device.id,
                    offer.serial,
                ))));
        }
    }

    fn drag_event(&mut self, index: usize, dropped: bool) {
        let device = &mut self.devices[index];
        let Some(incoming) = &device.drag.incoming else {
            return;
        };
        let key = incoming.key;
        let formats = incoming.offer.with_mime_types(|ms| {
            let mut formats = vec![];
            for f in ms.iter().filter_map(|m| format(m)) {
                if !formats.contains(&f) {
                    formats.push(f);
                }
            }
            formats
        });
        let info = NativeDragOffer {
            id: offer_id(device.id, incoming.serial),
            position: Some(incoming.position),
            formats,
            proposed_action: action(incoming.offer.action()),
        };
        if dropped {
            device
                .drag
                .dropped
                .push(device.drag.incoming.take().unwrap());
        }
        if let Some(window) = self.windows.get_mut(&key) {
            window
                .input_from(device.id)
                .push(UiEvent::NativeDrag(if dropped {
                    Event::RequestDrop(info)
                } else {
                    Event::Hover(info)
                }));
        }
    }
    fn finish_drag(&mut self, s: &WlDataSource, cancel: bool) {
        if let Some((seat_id, mut o)) = self.devices.iter_mut().find_map(|d| {
            d.drag
                .outgoing
                .take_if(|o| o.source.inner() == s)
                .map(|o| (d.id, o))
        }) {
            let outcome = o.outcome(cancel);
            o.stop_io(&self.handle);
            if let Some(w) = self.windows.get_mut(&o.owner) {
                w.input_from(seat_id)
                    .push(UiEvent::NativeDrag(Event::Finished {
                        id: o.request.id,
                        outcome,
                    }));
            }
        }
    }
}
impl DataSourceHandler for State {
    fn accept_mime(&mut self, _: &Connection, _: &Queue, _: &WlDataSource, _: Option<String>) {}
    fn send_request(
        &mut self,
        _: &Connection,
        _: &Queue,
        s: &WlDataSource,
        mime: String,
        pipe: WritePipe,
    ) {
        if let Some(bytes) = self.devices.iter().find_map(|d| d.clipboard.send(s, &mime)) {
            pipe::send(&self.handle, pipe, bytes);
            return;
        }
        if let Some(o) = self
            .devices
            .iter_mut()
            .filter_map(|d| d.drag.outgoing.as_mut())
            .find(|o| o.source.inner() == s)
            && format(&mime).is_some()
        {
            o.send(&self.handle, mime, pipe);
        }
    }
    fn cancelled(&mut self, _: &Connection, _: &Queue, s: &WlDataSource) {
        for d in &self.devices {
            d.clipboard.cancel(s);
        }
        self.finish_drag(s, true);
    }
    fn dnd_dropped(&mut self, _: &Connection, _: &Queue, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &Queue, s: &WlDataSource) {
        self.finish_drag(s, false);
    }
    fn action(&mut self, _: &Connection, _: &Queue, s: &WlDataSource, a: Action) {
        if let Some(o) = self
            .devices
            .iter_mut()
            .filter_map(|d| d.drag.outgoing.as_mut())
            .find(|o| o.source.inner() == s)
        {
            o.action = action(a);
        }
    }
}
pub(super) struct Trigger {
    pub seat: u32,
    pub pointer: Option<plico_renderer::PointerProperties>,
    pub press_serial: Option<u32>,
}

pub(super) fn begin(
    trigger: Option<Trigger>,
    state: &mut State,
    key: Key,
    host: &mut dyn Host,
    qh: &Queue,
    req: NativeDragRequest,
) {
    let Some(w) = state.windows.get_mut(&key) else {
        return;
    };
    let seat = trigger.as_ref().map(|trigger| trigger.seat).or(w.last_seat);
    let Some(d) = state.devices.iter_mut().find(|d| Some(d.id) == seat) else {
        w.events.push(UiEvent::NativeDrag(Event::Finished {
            id: req.id,
            outcome: Outcome::Canceled,
        }));
        return;
    };
    let grab = match trigger {
        Some(Trigger {
            pointer: Some(pointer),
            press_serial,
            ..
        }) => press_serial.and_then(|serial| d.input.take_pointer_press(key, pointer, serial)),
        _ => d.input.take_press(key, Some(req.touch)),
    };
    let serial = grab.map(|grab| grab.serial);
    let icon = serial
        .and_then(|_| w.render.drag_pixels(host, &req))
        .and_then(|img| icon::Icon::new(qh, &state.compositor, &state.shm, img));
    d.drag.start(key, w, qh, serial, req, icon);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_negotiated_formats_must_arrive_before_acknowledging_a_drop() {
        let text = decode(DropFormat::Text, transfer::TEXT, b"hello".to_vec());
        let html = decode(DropFormat::Html, transfer::HTML, b"<b>world</b>".to_vec());
        assert_eq!(complete_data(vec![]), None);
        assert_eq!(complete_data(vec![None, html.clone()]), None);
        assert_eq!(
            complete_data(vec![
                text.clone(),
                decode(DropFormat::Html, transfer::HTML, vec![0xff]),
            ]),
            None
        );
        assert_eq!(
            complete_data(vec![text.clone(), html.clone()]),
            Some(vec![text.unwrap(), html.unwrap()])
        );
    }

    #[test]
    fn negotiates_supported_actions_and_decodes_uri_list() {
        assert_eq!(
            actions(&[DropAction::Link, DropAction::Move, DropAction::Copy]),
            (Action::Copy | Action::Move, Action::Move)
        );
        assert_eq!(format("text/plain;charset=utf-8"), Some(DropFormat::Text));
        assert_eq!(
            decode(
                DropFormat::UriList,
                transfer::URI_LIST,
                b"# comment\r\nfile:///tmp/a%20b\r\n".to_vec()
            ),
            Some(DropData::Uris(vec!["file:///tmp/a%20b".into()].into()))
        );
    }
}
