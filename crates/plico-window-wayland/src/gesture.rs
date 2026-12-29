//! A gesture has one target from begin until end, even across pointer leaves.
use super::*;
use plico_renderer::{GestureEvent, GesturePhase, Point};
use wayland_client::{Dispatch, QueueHandle};
use wayland_protocols::wp::pointer_gestures::zv1::client::{
    zwp_pointer_gesture_hold_v1::{Event as HoldEvent, ZwpPointerGestureHoldV1 as Hold},
    zwp_pointer_gesture_pinch_v1::{Event, ZwpPointerGesturePinchV1 as Pinch},
    zwp_pointer_gesture_swipe_v1::{Event as SwipeEvent, ZwpPointerGestureSwipeV1 as Swipe},
    zwp_pointer_gestures_v1::ZwpPointerGesturesV1 as Manager,
};
wayland_client::delegate_noop!(State: Manager);
#[derive(Default)]
pub struct Gestures {
    pub manager: Option<Manager>,
    pub pinch: Option<Pinch>,
    pub swipe: Option<Swipe>,
    pub hold: Option<Hold>,
    targets: [Option<Target>; Gesture::ALL.len()],
    scale: f64,
}
impl Gestures {
    pub fn new(globals: &wayland_client::globals::GlobalList, qh: &QueueHandle<State>) -> Self {
        Self {
            manager: globals.bind(qh, 1..=3, ()).ok(),
            ..Default::default()
        }
    }
    fn relative_zoom(&mut self, scale: f64) -> f64 {
        // Wayland measures from begin. Tree multiplies by (1 + delta)
        // for each update, so consecutive factors must telescope.
        if !scale.is_finite() || scale <= 0. {
            return 0.;
        }
        let previous = std::mem::replace(&mut self.scale, scale);
        if previous > 0. {
            scale / previous - 1.
        } else {
            0.
        }
    }
    pub fn cancel(&mut self, windows: &mut Windows, id: u32, only_window: Option<Key>) {
        for kind in Gesture::ALL {
            let slot = &mut self.targets[kind as usize];
            if let Some(target) = slot.take_if(|t| only_window.is_none_or(|key| key == t.window)) {
                target.send(windows, id, kind, GesturePhase::Cancelled, [0.; 4]);
            }
        }
    }

    pub fn detach(&mut self, windows: &mut Windows, id: u32) {
        self.cancel(windows, id, None);
        if let Some(swipe) = self.swipe.take() {
            swipe.destroy();
        }
        if let Some(pinch) = self.pinch.take() {
            pinch.destroy();
        }
        if let Some(hold) = self.hold.take() {
            hold.destroy();
        }
    }
}

#[derive(Clone, Copy)]
enum Gesture {
    Swipe,
    Pinch,
    Hold,
}

impl Gesture {
    const ALL: [Self; 3] = [Self::Swipe, Self::Pinch, Self::Hold];
}

#[derive(Clone, Copy)]
struct Target {
    window: Key,
    position: Option<Point>,
    fingers: u32,
}

impl Target {
    fn send(
        self,
        windows: &mut Windows,
        id: u32,
        kind: Gesture,
        phase: GesturePhase,
        delta: [f64; 4],
    ) {
        let Some(window) = windows.get_mut(&self.window) else {
            return;
        };
        let mut events = window.input_from(id);
        match kind {
            Gesture::Swipe => events.push(pan(phase, self.position, delta[0], delta[1])),
            Gesture::Pinch => emit(&mut events, phase, self.position, delta),
            Gesture::Hold => events.push(UiEvent::Gesture(GestureEvent::Hold {
                position: self.position,
                fingers: Some(self.fingers),
                phase,
            })),
        }
    }
}

enum Step {
    Begin(Option<Key>, u32),
    Update([f64; 4]),
    End(bool),
}

impl Devices {
    fn gesture(&mut self, windows: &mut Windows, kind: Gesture, step: Step) {
        let index = kind as usize;
        let gestures = &mut self.gestures;
        let (target, phase, delta) = match step {
            Step::Begin(owner, fingers) => {
                // The protocol supplies deltas, not a center. Keep the starting
                // pointer position even if the pointer leaves mid-gesture.
                let target = owner.map(|window| Target {
                    window,
                    position: self
                        .input
                        .position
                        .filter(|_| self.pointer_target == Some(window)),
                    fingers,
                });
                gestures.targets[index] = target;
                if matches!(kind, Gesture::Pinch) {
                    gestures.scale = 1.;
                }
                (target, GesturePhase::Started, [0.; 4])
            }
            Step::Update(mut delta) => {
                if matches!(kind, Gesture::Pinch) {
                    delta[2] = gestures.relative_zoom(delta[2]);
                }
                (gestures.targets[index], GesturePhase::Changed, delta)
            }
            Step::End(cancelled) => {
                let phase = if cancelled {
                    GesturePhase::Cancelled
                } else {
                    GesturePhase::Ended
                };
                (gestures.targets[index].take(), phase, [0.; 4])
            }
        };
        if let Some(target) = target {
            target.send(windows, self.id, kind, phase, delta);
        }
    }
}

// Only the update payload differs between the three Wayland protocols.
macro_rules! gesture_dispatch {
    ($kind:ident, $event:ident, $field:ident $(, $update:pat => $delta:expr)?) => {
        impl Dispatch<$kind, ()> for State {
            fn event(
                state: &mut Self,
                proxy: &$kind,
                event: $event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
                let step = match event {
                    $event::Begin { surface, fingers, .. } => Step::Begin(state.owner(&surface), fingers),
                    $($update => Step::Update($delta),)?
                    $event::End { cancelled, .. } => Step::End(cancelled != 0),
                    _ => return,
                };
                if let Some(seat) = state.devices.iter_mut().find(|d| d.gestures.$field.as_ref() == Some(proxy)) {
                    seat.gesture(&mut state.windows, Gesture::$kind, step);
                }
            }
        }
    };
}

gesture_dispatch!(Hold, HoldEvent, hold);
gesture_dispatch!(Swipe, SwipeEvent, swipe,
    SwipeEvent::Update { dx, dy, .. } => [dx, dy, 0., 0.]
);
gesture_dispatch!(Pinch, Event, pinch,
    Event::Update { dx, dy, scale, rotation, .. } => [dx, dy, scale, rotation]
);

fn emit(
    events: &mut dyn Sink,
    phase: GesturePhase,
    position: Option<Point>,
    [delta_x, delta_y, zoom, clockwise]: [f64; 4],
) {
    for item in [
        GestureEvent::Pan {
            position,
            delta_x,
            delta_y,
            phase,
        },
        GestureEvent::Pinch {
            position,
            delta: zoom,
            phase,
        },
        GestureEvent::Rotation {
            position,
            delta: -clockwise,
            phase,
        },
    ]
    .map(UiEvent::Gesture)
    {
        events.push(item);
    }
}
fn pan(phase: GesturePhase, position: Option<Point>, delta_x: f64, delta_y: f64) -> UiEvent {
    UiEvent::Gesture(GestureEvent::Pan {
        phase,
        position,
        delta_x,
        delta_y,
    })
}

#[test]
fn pinch_round_trip_preserves_original_size() {
    let mut gestures = Gestures {
        scale: 1.,
        ..Default::default()
    };
    let mut actual = 1.;
    for scale in [1.2, 1.6, 2., 0.75, 1.] {
        actual *= 1. + gestures.relative_zoom(scale);
        assert!((actual - scale).abs() < 1e-9);
    }
}

#[test]
fn gesture_keeps_logical_distance_and_counterclockwise_degrees() {
    let mut events = vec![];
    emit(
        &mut events,
        GesturePhase::Changed,
        None,
        [1.5, -2., 0.25, 30.],
    );
    std::assert_matches!(
        events[..],
        [
            UiEvent::Gesture(GestureEvent::Pan {
                delta_x: 1.5,
                delta_y: -2.,
                ..
            }),
            UiEvent::Gesture(GestureEvent::Pinch { delta: 0.25, .. }),
            UiEvent::Gesture(GestureEvent::Rotation { delta: -30., .. })
        ]
    );
}
