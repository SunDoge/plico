//! Adapted from winit-wayland/src/data_transfer.rs, Apache-2.0, revision
//! d597ced770f3263f66ab901cc27bf7984e314465. Plico uses per-seat,
//! text-only PRIMARY and the same bounded transfer pipes as the clipboard.
//! See licenses/Winit-Apache-2.0.txt.
use super::*;
use plico_renderer::{
    Point, PointerButton, PointerPhase,
    transfer::{TEXT, mime::preferred_text_offer},
};
use sctk::{
    data_device_manager::WritePipe,
    primary_selection::{
        PrimarySelectionManagerState as Manager,
        device::{PrimarySelectionDevice as Device, PrimarySelectionDeviceHandler},
        selection::{PrimarySelectionSource as Source, PrimarySelectionSourceHandler},
    },
};
use std::rc::Rc;
use wayland_client::{QueueHandle, protocol::wl_seat::WlSeat};
use wayland_protocols::wp::primary_selection::zv1::client::{
    zwp_primary_selection_device_v1::ZwpPrimarySelectionDeviceV1,
    zwp_primary_selection_source_v1::ZwpPrimarySelectionSourceV1,
};

const TYPES: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];
struct Owned {
    window: Key,
    owner: u64,
    data_source: Source,
    bytes: Rc<Vec<u8>>,
}
struct Request {
    window: Key,
    target: u64,
    at: Point,
    result: Option<String>,
    transfer: Option<pipe::Receive>,
}
pub(super) struct Primary {
    manager: Option<Manager>,
    device: Option<Device>,
    owned: Option<Owned>,
    request: Option<Request>,
    handle: LoopHandle<'static, State>,
    generation: u64,
    serial: Option<u32>,
    last: Option<(Key, u64, u64)>,
}
impl Primary {
    pub fn new(
        globals: &wayland_client::globals::GlobalList,
        qh: &QueueHandle<State>,
        handle: LoopHandle<'static, State>,
    ) -> Self {
        Self {
            manager: Manager::bind(globals, qh).ok(),
            device: None,
            owned: None,
            request: None,
            handle,
            generation: 0,
            serial: None,
            last: None,
        }
    }
    pub fn attach(&mut self, seat: &WlSeat, qh: &QueueHandle<State>) {
        if self.device.is_none()
            && let Some(manager) = &self.manager
        {
            self.device = Some(manager.get_selection_device(qh, seat));
        }
    }
    pub fn detach(&mut self, seat: &WlSeat) {
        if self
            .device
            .as_ref()
            .is_some_and(|d| d.data().seat() == seat)
        {
            self.device = None;
            self.serial = None;
            self.last = None;
            self.owned = None;
            self.cancel_request();
        }
    }
    fn cancel_request(&mut self) {
        if let Some(request) = self.request.take()
            && let Some(transfer) = request.transfer
        {
            transfer.cancel(&self.handle);
        }
    }
    pub fn input(&mut self, seat: &WlSeat, serial: u32) {
        if self
            .device
            .as_ref()
            .is_some_and(|d| d.data().seat() == seat)
        {
            self.serial = Some(serial);
        }
    }
    pub fn remove(&mut self, key: Key) {
        self.last.take_if(|l| l.0 == key);
        if self.request.as_ref().is_some_and(|r| r.window == key) {
            self.cancel_request();
        }
        self.owned.take_if(|o| o.window == key);
    }
    pub fn publish(&mut self, qh: &QueueHandle<State>, key: Key, source: &dyn FrameSource) {
        let (Some(device), Some(manager), Some(serial)) =
            (&self.device, &self.manager, self.serial)
        else {
            return;
        };
        let Some((owner, text)) = source.primary_selection() else {
            return;
        };
        // A modifier key or Copy must not reclaim another client's selection.
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hash = DefaultHasher::new();
        text.hash(&mut hash);
        let next = (key, owner, hash.finish());
        if self.last.replace(next) == Some(next) {
            return;
        }
        if let Some(o) = &self.owned
            && o.window == key
            && o.owner == owner
        {
            if text.is_empty() {
                device.unset_selection(serial);
                self.owned = None;
                self.cancel_request();
                return;
            }
            if text.as_bytes() == o.bytes.as_slice() {
                return;
            }
        }
        if text.is_empty() {
            return;
        }
        let data_source = manager.create_selection_source(qh, TYPES);
        data_source.set_selection(device, serial);
        self.owned = Some(Owned {
            window: key,
            owner,
            data_source,
            bytes: Rc::new(text.into_bytes()),
        });
        self.cancel_request();
    }
    // A different seat can move the same editor's caret before a pipe completes.
    pub fn cancel_stale_paste(&mut self, key: Key, event: &UiEvent) {
        let invalidates = matches!(
            event,
            UiEvent::Focus(false)
                | UiEvent::TextInput(_)
                | UiEvent::Paste(_)
                | UiEvent::Ime(
                    plico_renderer::ImeEvent::Commit(_)
                        | plico_renderer::ImeEvent::CommitWithSelection { .. }
                        | plico_renderer::ImeEvent::Preedit { .. }
                        | plico_renderer::ImeEvent::StyledPreedit { .. }
                        | plico_renderer::ImeEvent::DeleteSurrounding { .. }
                        | plico_renderer::ImeEvent::DeleteRange { .. }
                )
        ) || matches!(event,UiEvent::Key(k) if k.phase==plico_renderer::KeyPhase::Down)
            || matches!(event,UiEvent::Pointer(p) if p.phase==PointerPhase::Down);
        if invalidates && self.request.as_ref().is_some_and(|r| r.window == key) {
            self.cancel_request();
        }
    }
    pub fn observe(&mut self, key: Key, event: &UiEvent, host: &mut dyn Host) -> bool {
        if self.device.is_none() {
            return false;
        }
        match event {
            UiEvent::Pointer(p) if p.phase == PointerPhase::Down => {
                if p.button == Some(PointerButton::Auxiliary)
                    && host.primary_paste_enabled()
                    && let Some(target) = host.source().primary_paste_target(p.position)
                {
                    self.read(key, target, p.position);
                }
                p.button == Some(PointerButton::Primary)
            }
            UiEvent::Pointer(p) => {
                p.phase == PointerPhase::Up && p.button == Some(PointerButton::Primary)
            }
            UiEvent::Key(k) if k.phase == plico_renderer::KeyPhase::Down => true,
            UiEvent::Ime(
                plico_renderer::ImeEvent::Enabled | plico_renderer::ImeEvent::Disabled,
            ) => false,
            UiEvent::TextInput(_) | UiEvent::Paste(_) | UiEvent::Ime(_) => true,
            _ => false,
        }
    }
    fn read(&mut self, window: Key, target: u64, at: Point) {
        self.cancel_request();
        self.generation = self.generation.wrapping_add(1);
        let mut req = Request {
            window,
            target,
            at,
            result: None,
            transfer: None,
        };
        if let Some(o) = &self.owned {
            req.result = String::from_utf8(o.bytes.as_ref().clone()).ok();
            self.request = Some(req);
            return;
        }
        let Some(offer) = self
            .device
            .as_ref()
            .and_then(|d| d.data().selection_offer())
        else {
            return;
        };
        let Some((mime, encoding)) = offer.with_mime_types(|types| {
            preferred_text_offer(types.iter(), TEXT)
                .map(|(name, encoding)| (name.clone(), encoding))
        }) else {
            return;
        };
        let Ok(pipe) = offer.receive(mime) else {
            return;
        };
        let Some(device) = &self.device else {
            return;
        };
        let seat = device.data().seat().clone();
        let generation = self.generation;
        if let Some(transfer) = pipe::receive(
            &self.handle,
            pipe,
            Default::default(),
            Box::new(move |state, bytes| {
                if let Some(d) = state.devices.iter_mut().find(|d| d.seat == seat)
                    && d.primary.generation == generation
                    && let Some(r) = &mut d.primary.request
                {
                    r.transfer = None;
                    r.result = Some(bytes.and_then(|b| encoding.decode(b)).unwrap_or_default());
                    if let Some(w) = state.windows.get_mut(&window) {
                        w.dirty = true;
                    }
                }
            }),
        ) {
            req.transfer = Some(transfer);
            self.request = Some(req);
        }
    }
    pub fn deliver(&mut self, key: Key, host: &mut dyn Host) -> bool {
        let Some(req) = self
            .request
            .take_if(|r| r.window == key && r.result.is_some())
        else {
            return false;
        };
        let text = req.result.unwrap_or_default();
        !text.is_empty()
            && host.primary_paste_enabled()
            && host.source().paste_primary(req.target, req.at, text)
    }
}
impl PrimarySelectionDeviceHandler for State {
    fn selection(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        device: &ZwpPrimarySelectionDeviceV1,
    ) {
        if let Some(seat) = self.devices.iter_mut().find(|seat| {
            seat.primary
                .device
                .as_ref()
                .is_some_and(|primary| primary.inner() == device)
        }) {
            seat.primary.cancel_request();
        }
    }
}
impl PrimarySelectionSourceHandler for State {
    fn send_request(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        source: &ZwpPrimarySelectionSourceV1,
        mime: String,
        fd: WritePipe,
    ) {
        let Some(primary) = self
            .devices
            .iter()
            .filter_map(|d| d.primary.owned.as_ref())
            .find(|primary| primary.data_source.inner() == source)
        else {
            return;
        };
        if TYPES.contains(&mime.as_str()) {
            pipe::send(&self.handle, fd, primary.bytes.clone());
        }
    }
    fn cancelled(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        source: &ZwpPrimarySelectionSourceV1,
    ) {
        for d in &mut self.devices {
            if d.primary
                .owned
                .take_if(|primary| primary.data_source.inner() == source)
                .is_some()
            {
                d.primary.cancel_request();
            }
        }
    }
}
