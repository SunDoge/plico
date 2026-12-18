//! Keep protocol objects and input serials together for the lifetime of wl_seat.
//! Focus aggregation follows winit-wayland/src/window/state.rs at
//! d597ced770f3263f66ab901cc27bf7984e314465 (licenses/Winit-Apache-2.0.txt).
//! Use lifetime IDs so queued events survive removal and protocol ID reuse.
use super::*;
use crate::{Devices, Windows, clipboard, constraint, drag, gesture, ime, primary, tablet};
use smithay_client_toolkit::{
    registry::RegistryHandler,
    seat::{Capability, keyboard::KeyboardData},
};
use wayland_client::{Dispatch, Proxy, WEnum, protocol::wl_seat};

pub(crate) struct SeatRegistry;

impl RegistryHandler<State> for SeatRegistry {
    fn new_global(
        state: &mut State,
        _: &Connection,
        qh: &Queue,
        name: u32,
        interface: &str,
        _: u32,
    ) {
        if interface == WlSeat::interface().name {
            state.bind_seat_global(qh, name);
        }
    }

    fn remove_global(state: &mut State, _: &Connection, _: &Queue, name: u32, interface: &str) {
        if interface == WlSeat::interface().name {
            state.remove_seat_global(name);
        }
    }
}

impl Dispatch<WlSeat, u32> for State {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        _: &u32,
        _: &Connection,
        qh: &Queue,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        else {
            return;
        };
        let Some(d) = state.devices.iter_mut().find(|d| d.seat == *seat) else {
            return;
        };
        for (wire, cap) in [
            (wl_seat::Capability::Touch, Capability::Touch),
            (wl_seat::Capability::Keyboard, Capability::Keyboard),
            (wl_seat::Capability::Pointer, Capability::Pointer),
        ] {
            if !capabilities.contains(wire) {
                d.detach_device(&mut state.windows, cap);
                continue;
            }
            match cap {
                Capability::Touch if d.touch.device.is_none() => {
                    let touch = seat.get_touch(qh, ());
                    d.touch.device = Some((seat.clone(), touch));
                }
                Capability::Keyboard if d.input.keyboard.is_none() => {
                    d.ime.attach(seat, qh);
                    let keyboard = seat.get_keyboard(qh, KeyboardData::new(seat.clone(), ()));
                    d.input.repeat.reset(keyboard.version());
                    d.input.keyboard = Some((seat.clone(), keyboard));
                    d.input.text.enable_compose();
                }
                Capability::Pointer if d.input.pointer.is_none() => {
                    let pointer = seat.get_pointer(qh, PointerData::new(seat.clone(), ()));
                    let cursor = state
                        .cursor_shapes
                        .as_ref()
                        .map(|m| m.get_shape_device(&pointer, qh));
                    let manager = d.gestures.manager.as_ref();
                    d.gestures.swipe = manager.map(|m| m.get_swipe_gesture(&pointer, qh, ()));
                    d.gestures.pinch = manager.map(|m| m.get_pinch_gesture(&pointer, qh, ()));
                    d.gestures.hold = manager
                        .filter(|m| m.version() >= 3)
                        .map(|m| m.get_hold_gesture(&pointer, qh, ()));
                    d.input.pointer = Some((
                        seat.clone(),
                        mouse_cursor::MousePointer::new(
                            pointer,
                            state.compositor.create_surface(qh),
                            cursor,
                        ),
                    ));
                }
                _ => {}
            }
        }
    }
}

impl State {
    pub(crate) fn bind_initial_seats(&mut self, qh: &Queue) {
        let names = self.globals.contents().with_list(|list| {
            list.iter()
                .filter(|global| global.interface == WlSeat::interface().name)
                .map(|global| global.name)
                .collect::<Vec<_>>()
        });
        for name in names {
            self.bind_seat_global(qh, name);
        }
    }

    pub(crate) fn bind_seat_global(&mut self, qh: &Queue, name: u32) {
        if let Ok(seat) = self.registry.bind_specific(qh, name, 1..=10, name) {
            self.bind_seat(qh, seat);
        }
    }

    fn remove_seat_global(&mut self, name: u32) {
        if let Some(i) = self
            .devices
            .iter()
            .position(|d| d.seat.data::<u32>() == Some(&name))
        {
            let mut d = self.devices.swap_remove(i);
            let seat = d.seat.clone();
            d.primary.detach(&seat);
            d.clipboard.detach();
            d.drag.detach(&mut self.windows, &self.handle);
            d.detach_tablet(&mut self.windows, &seat);
            for cap in [Capability::Touch, Capability::Keyboard, Capability::Pointer] {
                d.detach_device(&mut self.windows, cap);
            }
            if seat.version() >= 5 {
                seat.release();
            }
        }
    }

    fn bind_seat(&mut self, qh: &Queue, seat: WlSeat) {
        let globals = &self.globals;
        let mut drag = drag::Transfer::new(globals, qh, self.next_seat);
        let clipboard =
            clipboard::Selection::new(drag.manager.clone(), qh.clone(), self.handle.clone());
        if let Some(m) = &drag.manager {
            let device = std::rc::Rc::new(crate::data_device::Device::new(m, qh, &seat));
            clipboard.attach(&device);
            drag.device = Some(device);
        }
        let mut primary = primary::Primary::new(globals, qh, self.handle.clone());
        primary.attach(&seat, qh);
        let mut tablet = tablet::Tablet::new(globals, qh);
        tablet.attach(qh, seat.clone());
        let id = self.next_seat;
        self.next_seat += 1;
        self.devices.push(Devices {
            id,
            seat,
            drag,
            clipboard,
            primary,
            tablet,
            input: Default::default(),
            touch: Default::default(),
            constraint: constraint::Constraints::new(globals, qh),
            gestures: gesture::Gestures::new(globals, qh),
            ime: ime::Ime::new(globals, qh),
            keyboard_target: None,
            pointer_target: None,
            ime_target: None,
        });
    }
}
impl Devices {
    fn detach_device(&mut self, windows: &mut Windows, cap: Capability) {
        let seat = self.seat.clone();
        if cap == Capability::Touch {
            self.detach_touch(windows, &seat);
        }
        if cap == Capability::Keyboard
            && self
                .input
                .keyboard
                .as_ref()
                .is_some_and(|(s, _)| *s == seat)
        {
            if let Some((_, k)) = self.input.keyboard.take()
                && k.version() >= 3
            {
                k.release();
            }
            if let Some(w) = self.ime_target.take().and_then(|k| windows.get_mut(&k)) {
                self.ime
                    .deactivate_legacy(&seat, &mut w.input_from(self.id));
                self.ime.detach(&mut w.input_from(self.id));
            } else {
                self.ime.deactivate_legacy(&seat, &mut Vec::new());
                self.ime.detach(&mut Vec::new());
            }
            self.input.text = Default::default();
            self.input.repeat = Default::default();
            self.input.cancel_grab(Origin::Keyboard);
            self.keyboard_leave(windows);
        }
        if cap == Capability::Pointer
            && self.input.pointer.as_ref().is_some_and(|(s, _)| *s == seat)
        {
            self.gestures.detach(windows, self.id);
            self.cancel_scroll(windows);
            self.constraint.reset();
            self.cancel_surface_pointer(windows);
            self.input.pointer = None;
        }
    }
}
