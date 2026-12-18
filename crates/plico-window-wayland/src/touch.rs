use super::*;
use decor::{DecorationPress, DirectClick};
mod frame;
use plico_renderer::{
    Point, PointerButton, PointerEvent, PointerId, PointerPhase, PointerProperties, PointerType,
    TouchGeometry,
};
use wayland_client::{
    Dispatch, Proxy, QueueHandle,
    protocol::{
        wl_seat::WlSeat,
        wl_touch::{Event, WlTouch},
    },
};
type Queue = QueueHandle<State>;

#[derive(Default)]
pub(super) struct Touch {
    pub device: Option<(WlSeat, WlTouch)>,
    contacts: HashMap<i32, Contact>,
    frame: frame::Frame,
}
struct Contact {
    key: Key,
    pos: (f64, f64),
    primary: bool,
    decoration: Option<WlSurface>,
    decoration_press: Option<DecorationPress>,
    geometry: TouchGeometry,
}
impl Contact {
    fn update_geometry(&mut self, update: TouchGeometry) -> bool {
        let geometry = TouchGeometry {
            diameters: update.diameters.or(self.geometry.diameters),
            orientation: update.orientation.or(self.geometry.orientation),
        };
        std::mem::replace(&mut self.geometry, geometry) != geometry
    }
}

impl Devices {
    pub(super) fn cancel_surface_contacts(&mut self, key: Key, windows: &mut Windows) {
        let contacts: Vec<_> = self
            .touch
            .contacts
            .iter()
            .filter_map(|(&id, contact)| (contact.key == key).then_some(id))
            .collect();
        for id in contacts {
            self.contact(windows, id, PointerPhase::Cancel);
        }
    }

    fn contact(&mut self, windows: &mut Windows, id: i32, phase: PointerPhase) {
        let Some(c) = self.touch.contacts.get(&id) else {
            return;
        };
        if c.decoration.is_none()
            && let Some(w) = windows.get_mut(&c.key)
        {
            let buttons = u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move));
            let press = self.input.press_serial(c.key, input::Origin::Touch(id));
            w.input_from(self.id)
                .with_press_serial(press)
                .push(UiEvent::Pointer(PointerEvent {
                    phase,
                    button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                        .then_some(PointerButton::Primary),
                    buttons,
                    position: Point {
                        x: c.pos.0,
                        y: c.pos.1,
                    },
                    modifiers: self.input.modifiers,
                    properties: PointerProperties {
                        id: PointerId {
                            lo: id as u32,
                            hi: (1 << 29) | self.id,
                        },
                        primary: c.primary,
                        pointer_type: PointerType::Touch,
                        touch_geometry: c.geometry,
                        ..Default::default()
                    },
                }));
        }
        if matches!(phase, PointerPhase::Cancel | PointerPhase::Up) {
            if c.primary {
                self.input.release(input::Origin::Touch(id));
            }
            self.touch.contacts.remove(&id);
        }
    }
    pub fn detach_touch(&mut self, windows: &mut Windows, seat: &WlSeat) {
        if self.touch.device.as_ref().is_some_and(|(s, _)| s == seat)
            && let Some((_, device)) = self.touch.device.take()
        {
            self.cancel_contacts(windows);
            if device.version() >= 3 {
                device.release();
            }
        }
    }
    fn cancel_contacts(&mut self, windows: &mut Windows) {
        self.touch.frame.cancel();
        self.input.cancel_touch_grabs();
        while let Some(&id) = self.touch.contacts.keys().next() {
            self.contact(windows, id, PointerPhase::Cancel);
        }
    }
}
impl State {
    fn touch_down(
        &mut self,
        qh: &Queue,
        device: usize,
        (serial, time): (u32, u32),
        s: WlSurface,
        (id, pos): (i32, (f64, f64)),
        geometry: TouchGeometry,
    ) {
        let (key, decoration) = if let Some(key) = self.owner(&s) {
            (key, None)
        } else if let Some(key) = self.decoration_owner(&s) {
            (key, Some(s))
        } else {
            return;
        };
        let d = &mut self.devices[device];
        let primary = d.touch.contacts.is_empty();
        let mut decoration_press = None;
        if primary && let Some((seat, _)) = &d.touch.device {
            if let Some(surface) = &decoration {
                decoration_press = self.windows.get_mut(&key).unwrap().decoration_contact(
                    qh,
                    surface,
                    pos,
                    seat,
                    (serial, time),
                    DirectClick::Down,
                );
            } else {
                d.clipboard.input(seat, serial);
                d.primary.input(seat, serial);
                d.input.press(input::Grab::new(
                    key,
                    seat,
                    serial,
                    input::Origin::Touch(id),
                ));
            }
        }
        d.touch.contacts.insert(
            id,
            Contact {
                key,
                pos,
                primary,
                decoration,
                decoration_press,
                geometry,
            },
        );
        d.contact(&mut self.windows, id, PointerPhase::Down);
    }
    fn touch_up(
        &mut self,
        qh: &Queue,
        device: usize,
        (serial, time): (u32, u32),
        id: i32,
        geometry: TouchGeometry,
    ) {
        let d = &mut self.devices[device];
        if let Some(c) = d.touch.contacts.get_mut(&id) {
            c.update_geometry(geometry);
            if let Some(press) = c.decoration_press
                && let Some(s) = &c.decoration
                && let Some((seat, _)) = &d.touch.device
                && let Some(w) = self.windows.get_mut(&c.key)
            {
                w.decoration_contact(qh, s, c.pos, seat, (serial, time), DirectClick::Up(press));
            }
        }
        d.contact(&mut self.windows, id, PointerPhase::Up);
    }

    fn dispatch_touch_frame(&mut self, qh: &Queue, device: usize) {
        let mut pending = self.devices[device].touch.frame.take_pending();
        for (index, event) in pending.events.drain(..) {
            let sample = &pending.samples[index];
            let geometry = sample.geometry;
            match event {
                Event::Down {
                    serial,
                    time,
                    surface,
                    id,
                    x,
                    y,
                } => {
                    self.touch_down(qh, device, (serial, time), surface, (id, (x, y)), geometry);
                }
                Event::Up { serial, time, id } => {
                    self.touch_up(qh, device, (serial, time), id, geometry);
                }
                Event::Motion { id, x, y, .. } => {
                    let d = &mut self.devices[device];
                    if let Some(c) = d.touch.contacts.get_mut(&id) {
                        c.pos = (x, y);
                        c.update_geometry(geometry);
                        d.contact(&mut self.windows, id, PointerPhase::Move);
                    }
                }
                Event::Shape { id, .. } | Event::Orientation { id, .. } if !sample.positioned => {
                    let d = &mut self.devices[device];
                    if let Some(c) = d.touch.contacts.get_mut(&id)
                        && c.update_geometry(geometry)
                    {
                        d.contact(&mut self.windows, id, PointerPhase::Move);
                    }
                }
                _ => {}
            }
        }
        self.devices[device].touch.frame.recycle(pending);
    }
}

impl Dispatch<WlTouch, ()> for State {
    fn event(state: &mut Self, touch: &WlTouch, event: Event, _: &(), _: &Connection, qh: &Queue) {
        let Some(device) = state
            .devices
            .iter()
            .position(|d| d.touch.device.as_ref().is_some_and(|(_, t)| t == touch))
        else {
            return;
        };
        let d = &mut state.devices[device];
        if matches!(event, Event::Cancel) {
            d.cancel_contacts(&mut state.windows);
        } else if d.touch.frame.queue(event) {
            state.dispatch_touch_frame(qh, device);
        }
    }
}
