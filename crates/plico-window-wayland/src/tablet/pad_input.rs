//! Track tablet pad focus and apply ring, strip and dial updates at protocol frame boundaries.
use super::*;
use crate::Toplevel;
use plico_renderer::{TabletPadControl, TabletPadEvent};
use wayland_protocols::wp::tablet::zv2::client::{
    zwp_tablet_pad_dial_v2::{self as dial, ZwpTabletPadDialV2 as Dial},
    zwp_tablet_pad_group_v2::{self as group, ZwpTabletPadGroupV2 as Group},
    zwp_tablet_pad_ring_v2::{self as ring, ZwpTabletPadRingV2 as Ring},
    zwp_tablet_pad_strip_v2::{self as strip, ZwpTabletPadStripV2 as Strip},
    zwp_tablet_pad_v2 as pad,
};

#[derive(plico::Defaults)]
#[required(handle, id)]
pub(super) struct PadInput {
    handle: Pad,
    id: u64,
    focus: Option<Key>,
    groups: Vec<Group>,
    rings: Vec<(Ring, Contact)>,
    strips: Vec<(Strip, Contact)>,
    dials: Vec<(Dial, i64)>,
}

#[derive(Default)]
struct Contact {
    position: Option<f64>,
    stopped: bool,
    active: bool,
}

impl Contact {
    fn frame(&mut self, mut emit: impl FnMut(GesturePhase, Option<f64>)) {
        if let Some(value) = self.position.take() {
            let phase = if self.active {
                GesturePhase::Changed
            } else {
                self.active = true;
                GesturePhase::Started
            };
            emit(phase, Some(value));
        }
        if std::mem::take(&mut self.stopped) && std::mem::take(&mut self.active) {
            emit(GesturePhase::Ended, None);
        }
    }
}

impl Drop for PadInput {
    fn drop(&mut self) {
        for (ring, _) in &self.rings {
            ring.destroy();
        }
        for (strip, _) in &self.strips {
            strip.destroy();
        }
        for (dial, _) in &self.dials {
            dial.destroy();
        }
        for group in &self.groups {
            group.destroy();
        }
        self.handle.destroy();
    }
}

impl PadInput {
    pub(super) fn new(handle: Pad, id: u64) -> Self {
        Self::with_defaults(handle, id)
    }

    fn for_window(&self, windows: &mut Windows, seat: u32, control: TabletPadControl) {
        if let Some(window) = self.focus.and_then(|key| windows.get_mut(&key)) {
            emit_control(window, seat, self.id, control);
        }
    }

    pub(super) fn leave(&mut self, windows: &mut Windows, seat: u32) {
        let mut window = self.focus.take().and_then(|key| windows.get_mut(&key));
        let id = self.id;
        self.reset(|control| {
            if let Some(window) = &mut window {
                emit_control(window, seat, id, control);
            }
        });
    }

    fn reset(&mut self, mut emit: impl FnMut(TabletPadControl)) {
        for (index, (_, contact)) in self.rings.iter_mut().enumerate() {
            if std::mem::take(contact).active {
                emit(TabletPadControl::Ring {
                    index,
                    phase: GesturePhase::Cancelled,
                    degrees: None,
                });
            }
        }
        for (index, (_, contact)) in self.strips.iter_mut().enumerate() {
            if std::mem::take(contact).active {
                emit(TabletPadControl::Strip {
                    index,
                    phase: GesturePhase::Cancelled,
                    position: None,
                });
            }
        }
        for (_, detents) in &mut self.dials {
            *detents = 0;
        }
        emit(TabletPadControl::Focus(false));
    }

    pub(super) fn remove_window(&mut self, key: Key, windows: &mut Windows, seat: u32) {
        if self.focus == Some(key) {
            self.leave(windows, seat);
        }
    }
}

fn emit_control(window: &mut Toplevel, seat: u32, device: u64, control: TabletPadControl) {
    window
        .input_from(seat)
        .push(UiEvent::TabletPad(TabletPadEvent { device, control }));
}

/// Look up a child and its owning pad. Child lists are small and indexed in
/// announcement order, which also supplies the app-facing control index.
fn find_pad(
    state: &mut State,
    mut locate: impl FnMut(&PadInput) -> Option<usize>,
) -> Option<(&mut PadInput, &mut Windows, u32, usize)> {
    for seat in &mut state.devices {
        for pad in &mut seat.tablet.pads {
            if let Some(index) = locate(pad) {
                return Some((pad, &mut state.windows, seat.id, index));
            }
        }
    }
    None
}

impl Dispatch<Pad, ()> for State {
    event_created_child!(State, Pad, [pad::EVT_GROUP_OPCODE => (Group, ())]);

    fn event(state: &mut Self, pad: &Pad, event: pad::Event, _: &(), _: &Connection, _: &Queue) {
        let target = match &event {
            pad::Event::Enter { surface, .. } | pad::Event::Leave { surface, .. } => state
                .owner(surface)
                .or_else(|| state.decoration_owner(surface)),
            _ => None,
        };
        for seat in &mut state.devices {
            let Some(index) = seat
                .tablet
                .pads
                .iter()
                .position(|input| input.handle == *pad)
            else {
                continue;
            };
            if matches!(event, pad::Event::Removed) {
                seat.tablet
                    .pads
                    .swap_remove(index)
                    .leave(&mut state.windows, seat.id);
                return;
            }
            let input = &mut seat.tablet.pads[index];
            match event {
                pad::Event::Group { pad_group } => input.groups.push(pad_group),
                pad::Event::Enter { .. } if input.focus != target => {
                    input.leave(&mut state.windows, seat.id);
                    input.focus = target;
                    input.for_window(&mut state.windows, seat.id, TabletPadControl::Focus(true));
                }
                pad::Event::Leave { .. } if input.focus == target => {
                    input.leave(&mut state.windows, seat.id);
                }
                pad::Event::Button {
                    button,
                    state: WEnum::Value(button_state),
                    ..
                } => {
                    input.for_window(
                        &mut state.windows,
                        seat.id,
                        TabletPadControl::Button {
                            index: button,
                            pressed: button_state == pad::ButtonState::Pressed,
                        },
                    );
                }
                _ => {}
            }
            return;
        }
        if let pad::Event::Group { pad_group } = event {
            pad_group.destroy();
        }
    }
}

impl Dispatch<Group, ()> for State {
    event_created_child!(State, Group, [
        group::EVT_RING_OPCODE => (Ring, ()),
        group::EVT_STRIP_OPCODE => (Strip, ()),
        group::EVT_DIAL_OPCODE => (Dial, ())
    ]);

    fn event(
        state: &mut Self,
        group: &Group,
        event: group::Event,
        _: &(),
        _: &Connection,
        _: &Queue,
    ) {
        if let Some((input, windows, seat, index)) = find_pad(state, |pad| {
            pad.groups.iter().position(|handle| handle == group)
        }) {
            match event {
                group::Event::Ring { ring } => input.rings.push((ring, Contact::default())),
                group::Event::Strip { strip } => input.strips.push((strip, Contact::default())),
                group::Event::Dial { dial } => input.dials.push((dial, 0)),
                group::Event::ModeSwitch { mode, .. } => {
                    input.for_window(windows, seat, TabletPadControl::Mode { group: index, mode });
                }
                _ => {}
            }
        } else {
            match event {
                group::Event::Ring { ring } => ring.destroy(),
                group::Event::Strip { strip } => strip.destroy(),
                group::Event::Dial { dial } => dial.destroy(),
                _ => {}
            }
        }
    }
}

// Rings and strips report the same contact lifecycle. Only their coordinate
// systems and the name of the position event differ (tablet protocol v2).
macro_rules! pad_contact {
    ($proxy:ident, $module:ident, $list:ident, $event:ident { $value:ident } => $convert:expr) => {
        wayland_event!($proxy, (), |state, handle, event, _, _| {
            let Some((input, windows, seat, index)) = find_pad(state, |pad| {
                pad.$list.iter().position(|(item, _)| item == handle)
            }) else {
                return;
            };
            let Some(window) = input.focus.and_then(|key| windows.get_mut(&key)) else {
                return;
            };
            let contact = &mut input.$list[index].1;
            match event {
                $module::Event::$event { $value } => contact.position = Some($convert),
                $module::Event::Stop => contact.stopped = true,
                $module::Event::Frame { .. } => contact.frame(|phase, $value| {
                    let control = TabletPadControl::$proxy {
                        index,
                        phase,
                        $value,
                    };
                    emit_control(window, seat, input.id, control);
                }),
                _ => {}
            }
        });
    };
}

pad_contact!(Ring, ring, rings, Angle { degrees } => degrees.rem_euclid(360.));
pad_contact!(Strip, strip, strips, Position { position } => f64::from(position.min(65535)) / 65535.);

wayland_event!(Dial, (), |state, dial, event, _, _| {
    let Some((input, windows, seat, index)) = find_pad(state, |pad| {
        pad.dials.iter().position(|(handle, _)| handle == dial)
    }) else {
        return;
    };
    if input.focus.is_none() {
        return;
    }
    let pending = &mut input.dials[index].1;
    match event {
        dial::Event::Delta { value120 } => *pending += i64::from(value120),
        dial::Event::Frame { .. } => {
            let detents = std::mem::take(pending);
            if detents != 0 {
                input.for_window(
                    windows,
                    seat,
                    TabletPadControl::Dial {
                        index,
                        detents: detents as f64 / 120.,
                    },
                );
            }
        }
        _ => {}
    }
});
