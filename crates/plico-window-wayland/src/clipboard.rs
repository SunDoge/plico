//! The focused seat's regular selection. Keep clipboard and drag sources
//! separate even though Wayland delivers both on the same data device.
use super::{LoopHandle, State, data_device::Device as DataDevice, sctk};
use plico_window::{Clipboard, SelectionData, SelectionRead};
use sctk::data_device_manager::{DataDeviceManagerState, data_source::CopyPasteSource};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};
use wayland_client::{
    QueueHandle,
    protocol::{wl_data_source::WlDataSource, wl_seat::WlSeat},
};

type Handle = LoopHandle<'static, State>;

struct Owned {
    source: CopyPasteSource,
    data: std::collections::BTreeMap<String, Rc<Vec<u8>>>,
}

pub(super) struct Selection {
    manager: Option<Rc<DataDeviceManagerState>>,
    queue: QueueHandle<State>,
    handle: Handle,
    device: RefCell<Weak<DataDevice>>,
    serial: Cell<Option<u32>>,
    owned: RefCell<Option<Rc<Owned>>>,
    pending: RefCell<Vec<Weak<RefCell<Pending>>>>,
}

impl Selection {
    pub fn new(
        manager: Option<Rc<DataDeviceManagerState>>,
        queue: QueueHandle<State>,
        handle: Handle,
    ) -> Rc<Self> {
        Rc::new(Self {
            manager,
            queue,
            handle,
            device: Default::default(),
            serial: Default::default(),
            owned: Default::default(),
            pending: Default::default(),
        })
    }
    pub fn attach(&self, device: &Rc<DataDevice>) {
        *self.device.borrow_mut() = Rc::downgrade(device);
    }
    pub fn detach(&self) {
        self.device.take();
        self.serial.set(None);
        self.owned.take();
        self.selection_changed();
    }
    pub fn selection_changed(&self) {
        for pending in self
            .pending
            .take()
            .into_iter()
            .filter_map(|read| read.upgrade())
        {
            let done = {
                let mut read = pending.borrow_mut();
                read.data.clear();
                for transfer in read.transfers.drain(..) {
                    transfer.cancel(&self.handle);
                }
                read.complete.take()
            };
            if let Some(done) = done {
                done(SelectionData::default());
            }
        }
    }
    pub fn input(&self, seat: &WlSeat, serial: u32) {
        if self
            .device
            .borrow()
            .upgrade()
            .is_some_and(|d| &d.seat == seat)
        {
            self.serial.set(Some(serial));
        }
    }
    pub fn cancel(&self, source: &WlDataSource) {
        // The previous source may be cancelled after its replacement is set.
        self.owned
            .borrow_mut()
            .take_if(|o| o.source.inner() == source);
    }
    pub fn send(&self, source: &WlDataSource, mime: &str) -> Option<Rc<Vec<u8>>> {
        let owned = self.owned.borrow();
        let current = owned.as_ref().filter(|o| o.source.inner() == source)?;
        current.data.get(mime).cloned()
    }
    fn seat(&self) -> Result<(Rc<DataDevice>, u32), String> {
        self.device
            .borrow()
            .upgrade()
            .zip(self.serial.get())
            .ok_or_else(|| "Wayland clipboard requires an active input seat".into())
    }
}

impl Clipboard for Selection {
    fn formats(&self) -> Vec<String> {
        if let Some(local) = self.owned.borrow().as_ref() {
            return local.data.keys().cloned().collect();
        }
        self.device
            .borrow()
            .upgrade()
            .and_then(|d| d.selection_offer())
            .map(|o| o.with_mime_types(|types| types.to_vec()))
            .unwrap_or_default()
    }
    fn write(&self, data: SelectionData) -> Result<(), String> {
        let manager = self
            .manager
            .as_ref()
            .ok_or("No Wayland data device manager")?;
        let (device, serial) = self.seat()?;
        if data.is_empty()
            || data
                .keys()
                .any(|n| n.is_empty() || n.len() > 1024 || n.contains(['\0', '\r', '\n']))
        {
            return Err("Invalid clipboard format".into());
        }
        let mut data: std::collections::BTreeMap<_, _> =
            data.into_iter().map(|(m, b)| (m, Rc::new(b))).collect();
        if let Some(text) = data.get("text/plain").cloned() {
            data.entry("text/plain;charset=utf-8".into())
                .or_insert_with(|| text.clone());
            data.entry("UTF8_STRING".into()).or_insert(text);
        }
        let source = manager.create_copy_paste_source(&self.queue, data.keys());
        device.proxy.set_selection(Some(source.inner()), serial);
        self.owned.replace(Some(Rc::new(Owned { source, data })));
        self.selection_changed();
        Ok(())
    }
    fn clear_owned(&self) -> Result<(), String> {
        if self.owned.borrow().is_some() {
            let (device, serial) = self.seat()?;
            device.proxy.set_selection(None, serial);
            self.owned.take();
            self.selection_changed();
        }
        Ok(())
    }
    fn read(&self, formats: Vec<String>, complete: SelectionRead) {
        // Reading our own offer through a pipe would require a round trip and
        // could deadlock callers expecting copy then paste in one dispatch.
        let local = self.owned.borrow().clone();
        if let Some(local) = local {
            return complete(
                formats
                    .into_iter()
                    .filter_map(|m| Some((m.clone(), local.data.get(&m)?.as_ref().clone())))
                    .collect(),
            );
        }
        let Some(offer) = self
            .device
            .borrow()
            .upgrade()
            .and_then(|d| d.selection_offer())
        else {
            return complete(Default::default());
        };
        let pending = Rc::new(RefCell::new(Pending {
            complete: Some(complete),
            ..Default::default()
        }));
        let used = Rc::new(Cell::new(0));
        for mime in formats {
            if !offer.with_mime_types(|types| types.contains(&mime)) {
                continue;
            }
            let Ok(pipe) = offer.receive(mime.clone()) else {
                continue;
            };
            let item = pending.clone();
            if let Some(transfer) = super::pipe::receive(
                &self.handle,
                pipe,
                used.clone(),
                Box::new(move |_, bytes| {
                    let mut p = item.borrow_mut();
                    if let Some(bytes) = bytes {
                        p.data.insert(mime, bytes);
                    }
                    p.remaining -= 1;
                    p.finish_if_ready();
                }),
            ) {
                let mut read = pending.borrow_mut();
                read.transfers.push(transfer);
                read.remaining += 1;
            }
        }
        if pending.borrow().remaining != 0 {
            let mut reads = self.pending.borrow_mut();
            reads.retain(|read| read.strong_count() != 0);
            reads.push(Rc::downgrade(&pending));
        } else {
            pending.borrow_mut().finish_if_ready();
        }
    }
}

#[derive(Default)]
struct Pending {
    complete: Option<SelectionRead>,
    data: SelectionData,
    remaining: usize,
    transfers: Vec<super::pipe::Receive>,
}
impl Pending {
    fn finish_if_ready(&mut self) {
        if self.remaining == 0
            && let Some(done) = self.complete.take()
        {
            done(std::mem::take(&mut self.data));
        }
    }
}

/// Window-local handle. An input callback uses its originating seat, while
/// background work uses the most recently focused keyboard still in the window.
#[derive(Default)]
pub(super) struct Router {
    focused: RefCell<Vec<(u32, Weak<Selection>)>>,
    event: RefCell<Option<Weak<Selection>>>,
}

pub(super) struct EventSelection<'a> {
    router: &'a Router,
    previous: Option<Weak<Selection>>,
}
impl Drop for EventSelection<'_> {
    fn drop(&mut self) {
        self.router.event.replace(self.previous.take());
    }
}

impl Router {
    pub fn focus(&self, seat: u32, selection: &Rc<Selection>) {
        self.blur(seat);
        self.focused
            .borrow_mut()
            .push((seat, Rc::downgrade(selection)));
    }

    pub fn blur(&self, seat: u32) {
        self.focused.borrow_mut().retain(|(id, _)| *id != seat);
    }

    pub fn for_event(&self, selection: Option<&Rc<Selection>>) -> EventSelection<'_> {
        let previous = self
            .event
            .replace(Some(selection.map_or_else(Weak::new, Rc::downgrade)));
        EventSelection {
            router: self,
            previous,
        }
    }

    pub(super) fn current(&self) -> Option<Rc<Selection>> {
        if let Some(event) = self.event.borrow().as_ref() {
            return event.upgrade();
        }
        self.focused
            .borrow()
            .iter()
            .rev()
            .find_map(|(_, selection)| selection.upgrade())
    }
}
impl Clipboard for Router {
    fn formats(&self) -> Vec<String> {
        self.current().map(|s| s.formats()).unwrap_or_default()
    }
    fn write(&self, data: SelectionData) -> Result<(), String> {
        self.current().ok_or("No focused Wayland seat")?.write(data)
    }
    fn clear_owned(&self) -> Result<(), String> {
        self.current().map_or(Ok(()), |s| s.clear_owned())
    }
    fn read(&self, formats: Vec<String>, complete: SelectionRead) {
        if let Some(s) = self.current() {
            s.read(formats, complete)
        } else {
            complete(Default::default())
        }
    }
}
