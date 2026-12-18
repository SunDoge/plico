//! Normalize wheel notches and track the lifecycle of precision scrolls.
use plico_renderer::{GesturePhase, Point, WHEEL_LINE_DELTA, WheelDeltaMode};
use smithay_client_toolkit::seat::pointer::AxisScroll;
use wayland_client::protocol::wl_pointer::AxisSource;

#[derive(Default)]
pub(super) struct ScrollGesture {
    motion: Option<Motion>,
}

#[derive(Clone, Copy)]
struct Motion {
    source: AxisSource,
    axes: u8,
    origin: Point,
}

impl ScrollGesture {
    pub fn cancel(&mut self) -> Option<Point> {
        self.motion.take().map(|motion| motion.origin)
    }

    pub fn axis(
        &mut self,
        x: AxisScroll,
        y: AxisScroll,
        source: Option<AxisSource>,
        position: Point,
        mut emit: impl FnMut(Point, [f64; 2], WheelDeltaMode, GesturePhase),
    ) {
        let axes = |x, y| u8::from(x) | (u8::from(y) << 1);
        let stopped = axes(x.stop, y.stop);
        let discrete = x.value120 != 0 || y.value120 != 0 || x.discrete != 0 || y.discrete != 0;
        let previous = self.motion.map(|motion| motion.source);
        // Source is optional. A notch still identifies wheel input, even if a
        // different device on the seat previously started continuous motion.
        let source = source
            .or(discrete.then_some(AxisSource::Wheel))
            .or(previous);
        if source != previous
            && let Some(origin) = self.cancel()
        {
            emit(
                origin,
                [0.; 2],
                WheelDeltaMode::Pixel,
                GesturePhase::Cancelled,
            );
        }
        if let Some(source @ (AxisSource::Finger | AxisSource::Continuous)) = source {
            let mut motion = self.motion.unwrap_or(Motion {
                source,
                axes: 0,
                origin: position,
            });
            let moving = axes(x.absolute != 0., y.absolute != 0.);
            if moving != 0 {
                let phase = if motion.axes == 0 {
                    GesturePhase::Started
                } else {
                    GesturePhase::Changed
                };
                motion.axes |= moving;
                emit(
                    motion.origin,
                    [x.absolute, y.absolute],
                    WheelDeltaMode::Pixel,
                    phase,
                );
            }
            let remaining = motion.axes & !stopped;
            if motion.axes != 0 && remaining == 0 {
                emit(
                    motion.origin,
                    [0.; 2],
                    WheelDeltaMode::Pixel,
                    GesturePhase::Ended,
                );
            }
            motion.axes = remaining;
            self.motion = (remaining != 0).then_some(motion);
            return;
        }

        let (dx, precise_x) = scroll_delta(x);
        let (dy, precise_y) = scroll_delta(y);
        if dx != 0. || dy != 0. {
            let mode = if precise_x || precise_y {
                WheelDeltaMode::Pixel
            } else {
                WheelDeltaMode::Line
            };
            emit(position, [dx, dy], mode, GesturePhase::Changed);
        }
    }
}

fn scroll_delta(axis: AxisScroll) -> (f64, bool) {
    if axis.value120 != 0 {
        (f64::from(axis.value120) * WHEEL_LINE_DELTA / 120., false)
    } else if axis.discrete != 0 {
        (f64::from(axis.discrete) * WHEEL_LINE_DELTA, false)
    } else {
        (axis.absolute, axis.absolute != 0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn high_resolution_wheel_keeps_line_mode_for_partial_notches() {
        let axis = AxisScroll {
            absolute: 10.,
            discrete: 1,
            value120: 60,
            ..Default::default()
        };
        assert_eq!(scroll_delta(axis), (WHEEL_LINE_DELTA / 2., false));
        assert_eq!(
            scroll_delta(AxisScroll {
                value120: -120,
                ..axis
            }),
            (-WHEEL_LINE_DELTA, false)
        );
    }

    #[test]
    fn diagonal_precision_scroll_ends_after_both_axes_stop() {
        for source in [AxisSource::Finger, AxisSource::Continuous] {
            diagonal_scroll(source);
        }
    }

    fn diagonal_scroll(source: AxisSource) {
        let mut scroll = ScrollGesture::default();
        let mut events = Vec::new();
        let origin = Point { x: 12., y: 14. };
        let moved = Point { x: 70., y: 24. };
        let mut emit = |position, delta, mode, phase| {
            assert_eq!(position, origin);
            events.push((delta, mode, phase));
        };
        let empty = AxisScroll::default();
        let motion = AxisScroll {
            absolute: 10.,
            ..empty
        };
        let stop = AxisScroll {
            stop: true,
            ..empty
        };
        scroll.axis(motion, motion, Some(source), origin, &mut emit);
        scroll.axis(stop, motion, None, moved, &mut emit);
        scroll.axis(
            empty,
            AxisScroll {
                stop: true,
                ..motion
            },
            None,
            moved,
            &mut emit,
        );
        assert_eq!(
            events,
            [
                ([10., 10.], WheelDeltaMode::Pixel, GesturePhase::Started),
                ([0., 10.], WheelDeltaMode::Pixel, GesturePhase::Changed),
                ([0., 10.], WheelDeltaMode::Pixel, GesturePhase::Changed),
                ([0., 0.], WheelDeltaMode::Pixel, GesturePhase::Ended),
            ]
        );
        assert_eq!(scroll.cancel(), None);
    }

    #[test]
    fn a_wheel_notch_cancels_continuous_motion_even_without_a_source_event() {
        let mut scroll = ScrollGesture::default();
        let mut events = Vec::new();
        let origin = Point { x: 12., y: 14. };
        let moved = Point { x: 70., y: 24. };
        let mut emit = |position, delta, mode, phase| {
            events.push((position, delta, mode, phase));
        };
        let empty = AxisScroll::default();
        let motion = AxisScroll {
            absolute: 10.,
            ..empty
        };
        let notch = AxisScroll {
            value120: 60,
            ..motion
        };
        scroll.axis(
            empty,
            motion,
            Some(AxisSource::Continuous),
            origin,
            &mut emit,
        );
        scroll.axis(empty, motion, None, moved, &mut emit);
        scroll.axis(empty, notch, None, moved, &mut emit);
        assert_eq!(
            events,
            [
                (
                    origin,
                    [0., 10.],
                    WheelDeltaMode::Pixel,
                    GesturePhase::Started
                ),
                (
                    origin,
                    [0., 10.],
                    WheelDeltaMode::Pixel,
                    GesturePhase::Changed
                ),
                (
                    origin,
                    [0.; 2],
                    WheelDeltaMode::Pixel,
                    GesturePhase::Cancelled
                ),
                (
                    moved,
                    [0., WHEEL_LINE_DELTA / 2.],
                    WheelDeltaMode::Line,
                    GesturePhase::Changed
                ),
            ]
        );
        assert_eq!(scroll.cancel(), None);
    }
}
