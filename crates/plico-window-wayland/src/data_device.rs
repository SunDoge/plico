//! Data-device dispatch adapted from SCTK 0.21.1 (licenses/SCTK-MIT.txt).
//! The device tracks unassigned and clipboard offers. Once a drag offer is
//! assigned to a window, the drag controller owns its lifetime.
use super::{State, sctk};
use sctk::data_device_manager::{DataDeviceManagerState, ReadPipe, data_offer};
use std::{cell::RefCell, rc::Rc, sync::Mutex};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    protocol::{
        wl_data_device::{self, WlDataDevice},
        wl_data_device_manager::DndAction,
        wl_data_offer::{self, WlDataOffer},
        wl_seat::WlSeat,
    },
};

type Queue = QueueHandle<State>;

pub(super) struct Device {
    pub proxy: WlDataDevice,
    pub seat: WlSeat,
    unassigned: RefCell<Vec<Rc<Offer>>>,
    selection: RefCell<Option<Rc<Offer>>>,
}

impl Device {
    pub fn new(manager: &DataDeviceManagerState, qh: &Queue, seat: &WlSeat) -> Self {
        let proxy = manager.data_device_manager().get_data_device(seat, qh, ());
        Self {
            proxy,
            seat: seat.clone(),
            unassigned: RefCell::default(),
            selection: RefCell::default(),
        }
    }

    pub fn add_offer(&self, offer: WlDataOffer) {
        self.unassigned.borrow_mut().push(Rc::new(Offer(offer)));
    }

    pub fn take_offer(&self, offer: &WlDataOffer) -> Option<Rc<Offer>> {
        let mut unassigned = self.unassigned.borrow_mut();
        let index = unassigned
            .iter()
            .position(|pending| pending.matches(offer))?;
        Some(unassigned.swap_remove(index))
    }

    pub fn update_selection(&self, offer: Option<WlDataOffer>) {
        self.selection
            .replace(offer.and_then(|offer| self.take_offer(&offer)));
    }

    pub fn selection_offer(&self) -> Option<Rc<Offer>> {
        self.selection.borrow().clone()
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        self.selection.get_mut().take();
        self.unassigned.get_mut().clear();
        if self.proxy.version() >= 2 {
            self.proxy.release();
        }
    }
}

pub(super) struct Offer(WlDataOffer);

impl Offer {
    pub fn matches(&self, offer: &WlDataOffer) -> bool {
        self.0 == *offer
    }

    pub fn with_mime_types<T>(&self, read: impl FnOnce(&[String]) -> T) -> T {
        let data = self.0.data::<Mutex<OfferData>>().unwrap().lock().unwrap();
        read(&data.types)
    }

    pub fn action(&self) -> DndAction {
        if self.0.version() < 3 {
            return DndAction::Copy;
        }
        self.0
            .data::<Mutex<OfferData>>()
            .unwrap()
            .lock()
            .unwrap()
            .action
            .unwrap_or_else(DndAction::empty)
    }

    pub fn accept(
        &self,
        serial: u32,
        mime: Option<String>,
        allowed: DndAction,
        preferred: DndAction,
    ) {
        self.0.accept(serial, mime);
        if self.0.version() >= 3 {
            self.0.set_actions(allowed, preferred);
        }
    }

    pub fn receive(&self, mime: String) -> std::io::Result<ReadPipe> {
        data_offer::receive(&self.0, mime)
    }

    pub fn finish(&self) {
        if self.0.version() >= 3 {
            self.0.finish();
        }
    }
}

impl Drop for Offer {
    fn drop(&mut self) {
        self.0.destroy();
    }
}

#[derive(Default)]
struct OfferData {
    types: Vec<String>,
    action: Option<DndAction>,
}

impl Dispatch<WlDataOffer, Mutex<OfferData>> for State {
    fn event(
        state: &mut Self,
        offer: &WlDataOffer,
        event: wl_data_offer::Event,
        data: &Mutex<OfferData>,
        _: &Connection,
        _: &Queue,
    ) {
        match event {
            wl_data_offer::Event::Offer { mime_type } => data.lock().unwrap().types.push(mime_type),
            wl_data_offer::Event::Action {
                dnd_action: WEnum::Value(action),
            } => {
                let previous = data.lock().unwrap().action.replace(action);
                if previous != Some(action) {
                    state.drag_action_changed(offer);
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlDataDevice, ()> for State {
    wayland_client::event_created_child!(State, WlDataDevice, [
        0 => (WlDataOffer, Mutex::<OfferData>::default())
    ]);

    fn event(
        state: &mut Self,
        device: &WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &Queue,
    ) {
        state.handle_data_device(device, event);
    }
}
