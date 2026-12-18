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
    hold_target: Option<HoldTarget>,
    swipe_target: Option<(Key, Option<Point>)>,
    target: Option<(Key, Option<Point>)>,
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
        let matches_window = |key| only_window.is_none_or(|target| key == target);
        if let Some((key, position)) = self.swipe_target.take_if(|(key, _)| matches_window(*key))
            && let Some(window) = windows.get_mut(&key)
        {
            window
                .input_from(id)
                .push(pan(GesturePhase::Cancelled, position, 0., 0.));
        }
        if let Some((key, focal)) = self.target.take_if(|(key, _)| matches_window(*key))
            && let Some(w) = windows.get_mut(&key)
        {
            emit(
                &mut w.input_from(id),
                GesturePhase::Cancelled,
                focal,
                [0.; 4],
            );
        }
        if let Some(target) = self
            .hold_target
            .take_if(|target| matches_window(target.window))
            && let Some(window) = windows.get_mut(&target.window)
        {
            window
                .input_from(id)
                .push(target.event(GesturePhase::Cancelled));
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
struct HoldTarget {
    window: Key,
    position: Option<Point>,
    fingers: u32,
}
impl HoldTarget {
    fn event(self, phase: GesturePhase) -> UiEvent {
        UiEvent::Gesture(GestureEvent::Hold {
            position: self.position,
            fingers: Some(self.fingers),
            phase,
        })
    }
}

impl Dispatch<Hold, ()> for State {
    fn event(
        state: &mut Self,
        hold: &Hold,
        event: HoldEvent,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let owner = if let HoldEvent::Begin { ref surface, .. } = event {
            state.owner(surface)
        } else {
            None
        };
        let Some(seat) = state
            .devices
            .iter_mut()
            .find(|seat| seat.gestures.hold.as_ref() == Some(hold))
        else {
            return;
        };
        let (target, phase) = match event {
            HoldEvent::Begin { fingers, .. } => {
                let target = owner.map(|window| HoldTarget {
                    window,
                    position: seat
                        .input
                        .position
                        .filter(|_| seat.pointer_target == Some(window)),
                    fingers,
                });
                seat.gestures.hold_target = target;
                (target, GesturePhase::Started)
            }
            HoldEvent::End { cancelled, .. } => (
                seat.gestures.hold_target.take(),
                if cancelled == 0 {
                    GesturePhase::Ended
                } else {
                    GesturePhase::Cancelled
                },
            ),
            _ => return,
        };
        if let Some(target) = target
            && let Some(window) = state.windows.get_mut(&target.window)
        {
            window.input_from(seat.id).push(target.event(phase));
        }
    }
}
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
impl Dispatch<Pinch, ()> for State {
    fn event(
        state: &mut Self,
        p: &Pinch,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let owner = if let Event::Begin { ref surface, .. } = event {
            state.owner(surface)
        } else {
            None
        };
        let Some(d) = state
            .devices
            .iter_mut()
            .find(|d| d.gestures.pinch.as_ref() == Some(p))
        else {
            return;
        };
        let (key, phase, values) = match event {
            Event::Begin { .. } => {
                // The protocol supplies deltas, not a center. Keep the starting
                // pointer position even if the pointer leaves mid-gesture.
                d.gestures.target = owner.map(|key| {
                    let focal = d.input.position.filter(|_| d.pointer_target == Some(key));
                    (key, focal)
                });
                d.gestures.scale = 1.;
                (d.gestures.target, GesturePhase::Started, [0.; 4])
            }
            Event::Update {
                dx,
                dy,
                scale,
                rotation,
                ..
            } => {
                let delta = d.gestures.relative_zoom(scale);
                (
                    d.gestures.target,
                    GesturePhase::Changed,
                    [dx, dy, delta, rotation],
                )
            }
            Event::End { cancelled, .. } => (
                d.gestures.target.take(),
                if cancelled == 0 {
                    GesturePhase::Ended
                } else {
                    GesturePhase::Cancelled
                },
                [0.; 4],
            ),
            _ => return,
        };
        if let Some((key, focal)) = key
            && let Some(w) = state.windows.get_mut(&key)
        {
            emit(&mut w.input_from(d.id), phase, focal, values);
        }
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

impl Dispatch<Swipe, ()> for State {
    fn event(
        state: &mut Self,
        swipe: &Swipe,
        event: SwipeEvent,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let owner = if let SwipeEvent::Begin { ref surface, .. } = event {
            state.owner(surface)
        } else {
            None
        };
        let Some(d) = state
            .devices
            .iter_mut()
            .find(|d| d.gestures.swipe.as_ref() == Some(swipe))
        else {
            return;
        };
        let (target, phase, [dx, dy]) = match event {
            SwipeEvent::Begin { .. } => {
                d.gestures.swipe_target = owner.map(|key| {
                    (
                        key,
                        d.input.position.filter(|_| d.pointer_target == Some(key)),
                    )
                });
                (d.gestures.swipe_target, GesturePhase::Started, [0.; 2])
            }
            SwipeEvent::Update { dx, dy, .. } => {
                (d.gestures.swipe_target, GesturePhase::Changed, [dx, dy])
            }
            SwipeEvent::End { cancelled, .. } => (
                d.gestures.swipe_target.take(),
                if cancelled == 0 {
                    GesturePhase::Ended
                } else {
                    GesturePhase::Cancelled
                },
                [0.; 2],
            ),
            _ => return,
        };
        if let Some((key, position)) = target
            && let Some(window) = state.windows.get_mut(&key)
        {
            window.input_from(d.id).push(pan(phase, position, dx, dy));
        }
    }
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
    assert!(matches!(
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
    ));
}
