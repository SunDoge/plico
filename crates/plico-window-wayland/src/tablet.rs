//! Tablet tools report buttons and axes in any order within a protocol frame.
mod cursor;
mod pad_input;
pub(super) use cursor::CursorHost;

use super::*;
use plico_renderer::{
    GesturePhase, Modifiers, Point, PointerButton, PointerEvent, PointerId, PointerPhase,
    PointerProperties, PointerType, TabletToolKind, WHEEL_LINE_DELTA, WheelDeltaMode, WheelEvent,
};
use sctk::{globals::GlobalData, seat::pointer::cursor_shape::CursorShapeManager};
use wayland_client::{
    Dispatch, Proxy, QueueHandle, WEnum, event_created_child, globals::GlobalList,
    protocol::wl_seat::WlSeat,
};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape, WpCursorShapeDeviceV1,
};
use wayland_protocols::wp::tablet::zv2::client::{
    zwp_tablet_manager_v2::ZwpTabletManagerV2 as Manager,
    zwp_tablet_pad_v2::ZwpTabletPadV2 as Pad,
    zwp_tablet_seat_v2::{self as seat, ZwpTabletSeatV2 as Seat},
    zwp_tablet_tool_v2::{self as tool, ZwpTabletToolV2 as Tool},
    zwp_tablet_v2::{self as device, ZwpTabletV2 as Device},
};
type Queue = QueueHandle<State>;

pub(super) struct Tablet {
    manager: Option<Manager>,
    cursors: Option<CursorShapeManager>,
    seat: Option<(WlSeat, Seat)>,
    tools: HashMap<Tool, Pen>,
    devices: Vec<Device>,
    known_tools: Vec<KnownTool>,
    pads: Vec<pad_input::PadInput>,
    next_pad: u32,
    cursor_themes: crate::cursor::Images,
}

struct KnownTool {
    handle: Tool,
    kind: Option<TabletToolKind>,
}

fn tablet_tool_kind(kind: WEnum<tool::Type>) -> Option<TabletToolKind> {
    use tool::Type::*;
    Some(match kind {
        WEnum::Value(Pen) => TabletToolKind::Pen,
        WEnum::Value(Eraser) => TabletToolKind::Eraser,
        WEnum::Value(Brush) => TabletToolKind::Brush,
        WEnum::Value(Pencil) => TabletToolKind::Pencil,
        WEnum::Value(Airbrush) => TabletToolKind::Airbrush,
        WEnum::Value(Finger) => TabletToolKind::Finger,
        WEnum::Value(Mouse) => TabletToolKind::Mouse,
        WEnum::Value(Lens) => TabletToolKind::Lens,
        _ => return None,
    })
}

impl Tablet {
    pub fn new(globals: &GlobalList, qh: &Queue) -> Self {
        Self {
            manager: globals.bind(qh, 1..=2, ()).ok(),
            cursors: CursorShapeManager::bind(globals, qh).ok(),
            seat: None,
            tools: HashMap::new(),
            devices: Vec::new(),
            known_tools: Vec::new(),
            pads: Vec::new(),
            next_pad: 0,
            cursor_themes: Default::default(),
        }
    }
    pub fn attach(&mut self, qh: &Queue, seat: WlSeat) {
        if self.seat.is_none()
            && let Some(manager) = &self.manager
        {
            self.seat = Some((seat.clone(), manager.get_tablet_seat(&seat, qh, ())));
        }
    }
    pub fn has_tools(&self) -> bool {
        !self.tools.is_empty()
    }
    pub fn update_cursor(&mut self, key: Key, style: plico::CursorStyle, host: &CursorHost<'_>) {
        for (tool, pen) in &mut self.tools {
            if pen.decoration.is_some() || pen.key != key {
                continue;
            }
            pen.update_cursor(tool, style, host, &mut self.cursor_themes);
        }
    }
}

struct Pen {
    key: Key,
    tablet: Device,
    sample: Sample,
    enter_serial: u32,
    decoration: Option<WlSurface>,
    decoration_press: Option<decor::DecorationPress>,
    contact_serial: Option<u32>,
    device: Option<WpCursorShapeDeviceV1>,
    cursor: Option<(plico::CursorStyle, u32)>,
    cursor_surface: Option<WlSurface>,
    fallback_cursor_scale: Option<i32>,
    cursor_animation: Option<crate::cursor::Animation>,
}
impl Drop for Pen {
    fn drop(&mut self) {
        if let Some(device) = self.device.take() {
            device.destroy();
        }
        if let Some(surface) = self.cursor_surface.take() {
            surface.destroy();
        }
    }
}
struct Sample {
    properties: PointerProperties,
    position: Point,
    buttons: u32,
    pending: Vec<PendingEvent>,
    changed: bool,
}

enum PendingEvent {
    Pointer(PointerPhase, Option<PointerButton>, Option<u32>),
    Wheel(i32),
}

impl Sample {
    fn new(id: u32) -> Self {
        Self {
            properties: PointerProperties {
                id: PointerId {
                    lo: id,
                    hi: 2 << 29,
                },
                pointer_type: PointerType::Pen,
                ..Default::default()
            },
            position: Point { x: 0., y: 0. },
            buttons: 0,
            pending: vec![PendingEvent::Pointer(PointerPhase::Enter, None, None)],
            changed: false,
        }
    }
    fn update(&mut self, event: tool::Event, press: Option<u32>) {
        use tool::Event::*;
        match event {
            Motion { x, y } => self.position = Point { x, y },
            Pressure { pressure } => {
                self.properties.pressure = Some(f64::from(pressure.min(65535)) / 65535.)
            }
            Tilt { tilt_x, tilt_y } => {
                self.properties.tilt_x = Some(tilt_x);
                self.properties.tilt_y = Some(tilt_y);
            }
            Rotation { degrees } => self.properties.twist = Some(degrees),
            Slider { position } => {
                self.properties.tangential_pressure =
                    Some(f64::from(position.clamp(-65535, 65535)) / 65535.)
            }
            Wheel { clicks, .. } => {
                // Degrees describe the same motion. Mixing them with clicks
                // would double count when the compositor accumulates detents.
                if clicks != 0 {
                    self.pending.push(PendingEvent::Wheel(clicks));
                }
                return;
            }
            Down { .. } => self.pending.push(PendingEvent::Pointer(
                PointerPhase::Down,
                Some(PointerButton::Primary),
                press,
            )),
            Up => self.pending.push(PendingEvent::Pointer(
                PointerPhase::Up,
                Some(PointerButton::Primary),
                press,
            )),
            Button {
                button,
                state: WEnum::Value(state),
                ..
            } => {
                let button = match button {
                    0x14b => PointerButton::Secondary,
                    0x14c => PointerButton::Auxiliary,
                    _ => PointerButton::Other(button as u16),
                };
                let phase = if state == tool::ButtonState::Pressed {
                    PointerPhase::Down
                } else {
                    PointerPhase::Up
                };
                self.pending
                    .push(PendingEvent::Pointer(phase, Some(button), press));
            }
            ProximityOut => {
                self.pending
                    .push(PendingEvent::Pointer(PointerPhase::Leave, None, None))
            }
            _ => return,
        }
        self.changed = true;
    }
    fn flush(
        &mut self,
        modifiers: Modifiers,
        active_press: Option<u32>,
        mut emit: impl FnMut(UiEvent, Option<u32>),
    ) -> bool {
        if std::mem::take(&mut self.changed)
            && self
                .pending
                .iter()
                .all(|event| matches!(event, PendingEvent::Wheel(_)))
        {
            self.pending.insert(
                0,
                PendingEvent::Pointer(PointerPhase::Move, None, active_press),
            );
        }
        let mut left = false;
        for event in self.pending.drain(..) {
            let (phase, button, press) = match event {
                PendingEvent::Pointer(phase, button, press) => (phase, button, press),
                PendingEvent::Wheel(clicks) => {
                    emit(
                        UiEvent::Wheel(WheelEvent {
                            position: self.position,
                            delta_x: 0.,
                            delta_y: f64::from(clicks) * WHEEL_LINE_DELTA,
                            modifiers,
                            delta_mode: WheelDeltaMode::Line,
                            phase: GesturePhase::Changed,
                        }),
                        None,
                    );
                    continue;
                }
            };
            let mask = match button {
                Some(PointerButton::Primary) => 1,
                Some(PointerButton::Auxiliary) => 2,
                Some(PointerButton::Secondary) => 4,
                _ => 0,
            };
            let mut send = |phase, buttons| {
                emit(
                    UiEvent::Pointer(PointerEvent {
                        phase,
                        button,
                        buttons,
                        modifiers,
                        position: self.position,
                        properties: self.properties,
                    }),
                    press,
                )
            };
            match phase {
                PointerPhase::Down => self.buttons |= mask,
                PointerPhase::Up => self.buttons &= !mask,
                PointerPhase::Leave => {
                    left = true;
                    if self.buttons != 0 {
                        self.buttons = 0;
                        send(PointerPhase::Cancel, 0);
                    }
                }
                _ => {}
            }
            send(phase, self.buttons);
        }
        left
    }
}

impl Devices {
    pub(super) fn remove_surface_tablet(&mut self, key: Key, windows: &mut Windows) {
        let tools: Vec<_> = self
            .tablet
            .tools
            .iter()
            .filter(|(_, pen)| pen.key == key)
            .map(|(tool, _)| tool.clone())
            .collect();
        for tool in tools {
            self.end_tool(windows, &tool);
        }
        for pad in &mut self.tablet.pads {
            pad.remove_window(key, windows, self.id);
        }
    }

    fn end_tool(&mut self, windows: &mut Windows, tool: &Tool) {
        self.input
            .cancel_grab(input::Origin::Pen(tool.id().protocol_id()));
        if let Some(mut pen) = self.tablet.tools.remove(tool)
            && pen.decoration.is_none()
            && let Some(window) = windows.get_mut(&pen.key)
        {
            pen.sample.pending.clear();
            pen.sample.update(tool::Event::ProximityOut, None);
            pen.sample.flush(self.input.modifiers, None, |event, _| {
                window.input_from(self.id).push(event);
            });
        }
    }
    pub fn detach_tablet(&mut self, windows: &mut Windows, seat: &WlSeat) {
        if self.tablet.seat.as_ref().is_some_and(|(s, _)| s == seat)
            && let Some((_, tablet)) = self.tablet.seat.take()
        {
            for mut pad in self.tablet.pads.drain(..) {
                pad.leave(windows, self.id);
            }
            for KnownTool { handle: tool, .. } in std::mem::take(&mut self.tablet.known_tools) {
                self.end_tool(windows, &tool);
                tool.destroy();
            }
            for device in self.tablet.devices.drain(..) {
                device.destroy();
            }
            tablet.destroy();
        }
    }
}

impl Dispatch<Tool, ()> for State {
    fn event(
        state: &mut Self,
        tool: &Tool,
        event: tool::Event,
        _: &(),
        _: &Connection,
        qh: &Queue,
    ) {
        use tool::Event::*;
        let targets = if let ProximityIn { ref surface, .. } = event {
            Some((state.decoration_owner(surface), state.owner(surface)))
        } else {
            None
        };
        let Some((d, index)) = state.devices.iter_mut().find_map(|d| {
            let index = d
                .tablet
                .known_tools
                .iter()
                .position(|t| &t.handle == tool)?;
            Some((d, index))
        }) else {
            return;
        };
        match event {
            Type { tool_type } => d.tablet.known_tools[index].kind = tablet_tool_kind(tool_type),
            ProximityIn {
                tablet,
                surface,
                serial,
            } => {
                d.end_tool(&mut state.windows, tool);
                let (decoration, owner) = targets.unwrap();
                if let Some(key) = decoration.or(owner) {
                    let mut sample = Sample::new(tool.id().protocol_id());
                    sample.properties.tablet_tool = d.tablet.known_tools[index].kind;
                    d.tablet.tools.insert(
                        tool.clone(),
                        Pen {
                            key,
                            tablet,
                            enter_serial: serial,
                            decoration: decoration.map(|_| surface),
                            decoration_press: None,
                            contact_serial: None,
                            device: d
                                .tablet
                                .cursors
                                .as_ref()
                                .map(|m| m.inner().get_tablet_tool_v2(tool, qh, GlobalData)),
                            cursor: None,
                            cursor_surface: None,
                            fallback_cursor_scale: None,
                            cursor_animation: None,
                            sample,
                        },
                    );
                }
            }
            Removed => {
                d.tablet.known_tools.swap_remove(index);
                d.end_tool(&mut state.windows, tool);
                tool.destroy();
            }
            _ => {
                let Some(pen) = d.tablet.tools.get_mut(tool) else {
                    return;
                };
                if let Some(surface) = &pen.decoration {
                    match event {
                        Frame { time } => {
                            let mut left = false;
                            if let Some((seat, _)) = &d.tablet.seat
                                && let Some(window) = state.windows.get_mut(&pen.key)
                            {
                                let p = pen.sample.position;
                                for event in pen.sample.pending.drain(..) {
                                    let PendingEvent::Pointer(phase, button, press) = event else {
                                        continue;
                                    };
                                    left |= phase == PointerPhase::Leave;
                                    if button == Some(PointerButton::Primary)
                                        && let Some(serial) = press
                                    {
                                        let click = match phase {
                                            PointerPhase::Down => Some(decor::DirectClick::Down),
                                            PointerPhase::Up => pen
                                                .decoration_press
                                                .take()
                                                .map(decor::DirectClick::Up),
                                            _ => None,
                                        };
                                        if let Some(click) = click {
                                            pen.decoration_press = window.decoration_contact(
                                                qh,
                                                surface,
                                                (p.x, p.y),
                                                seat,
                                                (serial, time),
                                                click,
                                            );
                                        }
                                    }
                                }
                            } else {
                                left = pen.sample.pending.iter().any(|p| {
                                    matches!(p, PendingEvent::Pointer(PointerPhase::Leave, _, _))
                                });
                            }
                            if left {
                                d.tablet.tools.remove(tool);
                            }
                        }
                        _ => {
                            if let Down { serial } = event {
                                pen.contact_serial = Some(serial);
                            }
                            let press = if matches!(event, Up | ProximityOut) {
                                pen.contact_serial.take()
                            } else {
                                pen.contact_serial
                            };
                            pen.sample.update(event, press);
                        }
                    }
                    return;
                }
                let origin = input::Origin::Pen(tool.id().protocol_id());
                if let Down { serial }
                | Button {
                    serial,
                    state: WEnum::Value(tool::ButtonState::Pressed),
                    ..
                } = event
                    && let Some((seat, _)) = &d.tablet.seat
                {
                    d.clipboard.input(seat, serial);
                    d.primary.input(seat, serial);
                    let grab = input::Grab::new(pen.key, seat, serial, origin);
                    if matches!(event, Down { .. }) {
                        d.input.press(grab);
                    } else {
                        d.input.remember(grab);
                    }
                } else if matches!(event, Up) {
                    d.input.release(origin);
                }
                if matches!(event, Frame { .. }) {
                    let press = d.input.press_serial(pen.key, origin);
                    if let Some(window) = state.windows.get_mut(&pen.key)
                        && pen.sample.flush(d.input.modifiers, press, |event, press| {
                            window.input_from(d.id).with_press_serial(press).push(event);
                        })
                    {
                        d.input.cancel_grab(origin);
                        d.tablet.tools.remove(tool);
                    }
                } else {
                    // A later button transition in this frame can change the
                    // active grab before we dispatch the queued event.
                    let press = if matches!(event, Down { .. } | Button { .. }) {
                        d.input.press_serial(pen.key, origin)
                    } else {
                        None
                    };
                    pen.sample.update(event, press);
                }
            }
        }
    }
}

wayland_client::delegate_noop!(State: ignore Manager);
impl Dispatch<Seat, ()> for State {
    event_created_child!(State, Seat, [
        seat::EVT_TABLET_ADDED_OPCODE => (Device, ()),
        seat::EVT_TOOL_ADDED_OPCODE => (Tool, ()),
        seat::EVT_PAD_ADDED_OPCODE => (Pad, ())
    ]);
    fn event(state: &mut Self, seat: &Seat, event: seat::Event, _: &(), _: &Connection, _: &Queue) {
        let device = state
            .devices
            .iter_mut()
            .find(|d| d.tablet.seat.as_ref().is_some_and(|(_, s)| s == seat));
        match (device, event) {
            (Some(d), seat::Event::ToolAdded { id }) => d.tablet.known_tools.push(KnownTool {
                handle: id,
                kind: None,
            }),
            (Some(d), seat::Event::TabletAdded { id }) => d.tablet.devices.push(id),
            (Some(d), seat::Event::PadAdded { id }) => {
                let device = (u64::from(d.id) << 32) | u64::from(d.tablet.next_pad);
                d.tablet.next_pad += 1;
                d.tablet.pads.push(pad_input::PadInput::new(id, device));
            }
            (_, seat::Event::ToolAdded { id }) => id.destroy(),
            (_, seat::Event::TabletAdded { id }) => id.destroy(),
            (_, seat::Event::PadAdded { id }) => id.destroy(),
            _ => {}
        }
    }
}
impl Dispatch<Device, ()> for State {
    fn event(
        state: &mut Self,
        device: &Device,
        event: device::Event,
        _: &(),
        _: &Connection,
        _: &Queue,
    ) {
        if matches!(event, device::Event::Removed) {
            for d in &mut state.devices {
                let Some(index) = d.tablet.devices.iter().position(|t| t == device) else {
                    continue;
                };
                d.tablet.devices.swap_remove(index);
                // A compositor can keep a tool alive after unplugging its
                // tablet. End only the proximity session tied to this tablet.
                let tools = d
                    .tablet
                    .tools
                    .iter()
                    .filter(|(_, pen)| pen.tablet == *device)
                    .map(|(tool, _)| tool.clone())
                    .collect::<Vec<_>>();
                for tool in tools {
                    d.end_tool(&mut state.windows, &tool);
                }
                break;
            }
            device.destroy();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use tool::Event::*;

    fn flush(pen: &mut Sample, events: &mut Vec<UiEvent>) -> bool {
        pen.flush(Modifiers::default(), None, |event, _| {
            events.push(event);
        })
    }

    #[test]
    fn axes_are_applied_to_the_whole_frame() {
        let mut pen = Sample::new(47);
        let mut events = Vec::new();
        pen.update(Down { serial: 13 }, Some(13));
        pen.update(Motion { x: 12.5, y: 64.25 }, None);
        pen.update(Pressure { pressure: 65535 }, None);
        pen.update(
            Tilt {
                tilt_x: -22.,
                tilt_y: 6.,
            },
            None,
        );
        pen.update(Slider { position: -65535 }, None);
        pen.update(Rotation { degrees: 98. }, None);
        assert!(!flush(&mut pen, &mut events));
        let [UiEvent::Pointer(enter), UiEvent::Pointer(down)] = events.as_slice() else {
            panic!()
        };
        assert_eq!(enter.phase, PointerPhase::Enter);
        assert_eq!(down.phase, PointerPhase::Down);
        assert_eq!(down.buttons, 1);
        assert_eq!(down.position, Point { x: 12.5, y: 64.25 });
        assert_eq!(down.properties.pointer_type, PointerType::Pen);
        assert_eq!(down.properties.id.lo, 47);
        assert_eq!(down.properties.pressure, Some(1.));
        assert_eq!(down.properties.tangential_pressure, Some(-1.));
        assert_eq!(down.properties.tilt_x, Some(-22.));
        assert_eq!(down.properties.twist, Some(98.));
        events.clear();
        pen.update(Pressure { pressure: 0 }, None);
        flush(&mut pen, &mut events);
        flush(&mut pen, &mut events);
        let [UiEvent::Pointer(moved)] = events.as_slice() else {
            panic!()
        };
        assert_eq!(moved.phase, PointerPhase::Move);
        assert_eq!(moved.buttons, 1);
        assert_eq!(moved.properties.pressure, Some(0.));
    }

    #[test]
    fn proximity_loss_cancels_only_held_buttons() {
        for released in [false, true] {
            let mut pen = Sample::new(4);
            let mut events = Vec::new();
            pen.update(Down { serial: 1 }, Some(1));
            flush(&mut pen, &mut events);
            events.clear();
            if released {
                pen.update(Up, None);
            }
            pen.update(ProximityOut, None);
            assert!(flush(&mut pen, &mut events));
            let [UiEvent::Pointer(end), UiEvent::Pointer(leave)] = events.as_slice() else {
                panic!()
            };
            assert_eq!(
                end.phase,
                if released {
                    PointerPhase::Up
                } else {
                    PointerPhase::Cancel
                }
            );
            assert_eq!(end.buttons, 0);
            assert_eq!(leave.phase, PointerPhase::Leave);
        }
    }
}
