//! Wheel, touch and overlay scrollbar interaction.
use plico_renderer::{
    GesturePhase, PointerButton, PointerId, PointerPhase, PointerType, UiEvent, WheelDeltaMode,
};

use super::{ScrollAxis, ScrollWidget};
use crate::widget::{EventCx, EventResult};

#[derive(Clone, Copy)]
pub(super) struct ScrollbarDrag {
    axis: ScrollAxis,
    pointer: f64,
    offset: f64,
    range: f32,
}

pub(super) struct TouchDrag {
    pointer: PointerId,
    start_x: f64,
    start_y: f64,
    start_offset: f32,
    start_cross_offset: f32,
    active: bool,
}

impl ScrollWidget {
    fn defer_snap(&mut self, now: std::time::Duration, result: EventResult) -> EventResult {
        if result.handled && self.snap.is_some() {
            self.clear_snap_anchor();
            self.snap_at = Some(now + super::snap::QUIET);
        }
        result
    }

    pub(super) fn observe_touch_down(&mut self, event: &plico_renderer::PointerEvent) {
        if self.style.disabled || !self.scrollable() {
            return;
        }
        if event.properties.pointer_type == PointerType::Touch
            && !self.touch_drag.as_ref().is_some_and(|t| t.active)
        {
            self.touch_drag = Some(TouchDrag {
                pointer: event.properties.id,
                start_x: event.position.x,
                start_y: event.position.y,
                start_offset: self.primary.offset,
                start_cross_offset: self.secondary_offset(),
                active: false,
            });
        }
    }

    pub(super) fn handle_scroll_event(
        &mut self,
        cx: &mut EventCx<'_>,
        event: &UiEvent,
    ) -> EventResult {
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        match event {
            // Both pixel and line inputs reach the tree normalized to DIPs
            // by the host. The mode records provenance, not measurement units.
            UiEvent::Wheel(event) => {
                let axes_resolved = cx
                    .wheel_route
                    .as_ref()
                    .is_some_and(|route| route.axes_resolved);
                let (x, y) = if !axes_resolved && event.delta_x == 0. && event.modifiers.shift() {
                    (event.delta_y, 0.)
                } else {
                    (event.delta_x, event.delta_y)
                };
                let (cross, delta) = self.axis.orient(x, y);
                let cross_tracked = if cross.is_finite()
                    && cross != 0.
                    && let Some(events) = &mut self.cross_scroll
                {
                    let area = self.axis.rect(cx.rect());
                    let (position, _) = self.axis.orient(event.position.x, event.position.y);
                    let ratio = (position - area.x0) / area.width().max(1.);
                    events.push((ratio as f32, cross as f32));
                    true
                } else {
                    false
                };
                let interrupted = event.delta_mode == WheelDeltaMode::Pixel
                    && (x != 0.
                        || y != 0.
                        || matches!(event.phase, GesturePhase::Started | GesturePhase::Changed))
                    && self.wheel_motion.take().is_some();
                let previous = self.primary.offset;
                let previous_cross = self.secondary_offset();
                let cross_axis = self.axis.other();
                let along_delta = self.logical_delta(delta as f32);
                let cross_delta = self.axis_delta(cross_axis, cross as f32);
                let smooth = cx.smooth_wheel && event.delta_mode == WheelDeltaMode::Line;
                let notch = if event.delta_mode == WheelDeltaMode::Line {
                    self.snap_notch(along_delta, cx.now, cx.smooth_wheel)
                } else {
                    None
                };
                let normal_delta = if notch.is_some() { 0. } else { along_delta };
                let (mut result, mut used) = if smooth {
                    let used = self.queue_wheel(
                        [normal_delta, if cross_tracked { 0. } else { cross_delta }],
                        cx.now,
                    );
                    let result = if used != [0.; 2] {
                        self.snap_at = None;
                        EventResult::REPAINT
                    } else {
                        EventResult::IGNORED
                    };
                    (result, used)
                } else {
                    let result = self.scroll_axes_to(
                        self.primary.offset + normal_delta,
                        previous_cross + cross_delta,
                    );
                    (
                        result,
                        [
                            self.primary.offset - previous,
                            self.secondary_offset() - previous_cross,
                        ],
                    )
                };
                if let Some(notch) = &notch
                    && notch.handled
                {
                    used[0] = along_delta;
                    result.handled = true;
                    result.request_rebuild |= notch.request_rebuild;
                    result.request_layout |= notch.request_layout;
                    result.request_paint |= notch.request_paint;
                }
                if used[0] != 0. && notch.is_none() {
                    self.clear_snap_anchor();
                }
                if used != [0.; 2] {
                    self.bars.reveal(cx.now);
                }
                result.handled |= cross_tracked || interrupted;
                result.request_rebuild |= cross_tracked;
                if result.handled
                    && let Some(route) = &mut cx.wheel_route
                {
                    let cross = if cross_tracked {
                        0.
                    } else {
                        unused_delta(cross, used[1])
                    };
                    let along = unused_delta(delta, used[0]);
                    let (x, y) = self.axis.orient(cross, along);
                    route.remaining = Some(kurbo::Vec2::new(x, y));
                }
                if notch.is_none() && !smooth && (self.primary.offset != previous || interrupted) {
                    self.defer_snap(cx.now, result)
                } else {
                    result
                }
            }
            UiEvent::Key(event)
                if event.phase == plico_renderer::KeyPhase::Down && event.modifiers.is_empty() =>
            {
                let delta = match (event.key.as_str(), self.axis) {
                    ("ArrowUp", ScrollAxis::Vertical) => -40.,
                    ("ArrowDown", ScrollAxis::Vertical) => 40.,
                    ("ArrowLeft", ScrollAxis::Horizontal) => self.logical_delta(-40.),
                    ("ArrowRight", ScrollAxis::Horizontal) => self.logical_delta(40.),
                    ("PageUp", _) => -self.primary.viewport,
                    ("PageDown", _) => self.primary.viewport,
                    _ => return EventResult::IGNORED,
                };
                self.snap_notch(delta, cx.now, cx.smooth_wheel)
                    .unwrap_or(EventResult::IGNORED)
            }
            UiEvent::Pointer(event) => {
                let point = kurbo::Point::new(event.position.x, event.position.y);
                let (_, along) = self.axis.orient(point.x, point.y);
                let pull_position = if self.horizontal_rtl() { -along } else { along };
                if let Some((pointer, start)) = self.pull_start
                    && pointer == event.properties.id
                {
                    match event.phase {
                        PointerPhase::Move if pull_position >= start => {
                            return EventResult::HANDLED;
                        }
                        PointerPhase::Up | PointerPhase::Cancel => {
                            self.pull_start = None;
                            if event.phase == PointerPhase::Up && pull_position - start >= 56. {
                                self.refresh_requested = true;
                                return EventResult::REBUILD;
                            }
                            return EventResult::HANDLED;
                        }
                        _ => {}
                    }
                }
                match event.phase {
                    PointerPhase::Down if event.button == Some(PointerButton::Primary) => {
                        let bar = self
                            .bars_accept_press()
                            .then(|| self.scrollbar_at(cx.rect(), point))
                            .flatten();
                        let Some((axis, bar)) = bar else {
                            if self.pull_to_refresh && self.primary.offset <= Self::OFFSET_EPSILON {
                                self.pull_start = Some((event.properties.id, pull_position));
                                return EventResult::HANDLED;
                            }
                            if event.properties.pointer_type == PointerType::Touch
                                && self.scrollable()
                            {
                                self.observe_touch_down(event);
                                return EventResult::HANDLED;
                            }
                            return EventResult::IGNORED;
                        };
                        let position = self.position(axis).unwrap();
                        self.stop_scroll_motion();
                        self.bars.reveal(cx.now);
                        let thumb = axis.rect(bar.thumb);
                        let (_, along) = axis.orient(point.x, point.y);
                        if along >= thumb.y0 && along < thumb.y1 {
                            self.drag = Some(ScrollbarDrag {
                                axis,
                                pointer: along,
                                offset: f64::from(position.offset),
                                range: position.range(),
                            });
                            EventResult::HANDLED
                        } else {
                            let page = position.viewport * 0.9;
                            let delta =
                                self.axis_delta(axis, if along < thumb.y0 { -page } else { page });
                            if axis == self.axis
                                && let Some(result) =
                                    self.snap_notch(delta, cx.now, cx.smooth_wheel)
                            {
                                return EventResult {
                                    handled: true,
                                    ..result
                                };
                            }
                            let result = self.scroll_axis_to(axis, position.offset + delta);
                            let result = EventResult {
                                handled: true,
                                ..result
                            };
                            if axis == self.axis {
                                self.defer_snap(cx.now, result)
                            } else {
                                result
                            }
                        }
                    }
                    PointerPhase::Down
                        if event.properties.pointer_type == PointerType::Touch
                            && self.scrollable() =>
                    {
                        self.observe_touch_down(event);
                        EventResult::HANDLED
                    }
                    PointerPhase::Move if let Some(mut drag) = self.drag => {
                        let axis = drag.axis;
                        let Some(bar) = self
                            .scrollbar(axis, cx.rect())
                            .filter(|bar| bar.travel > 0.)
                        else {
                            return EventResult::HANDLED;
                        };
                        let (_, along) = axis.orient(point.x, point.y);
                        let change =
                            self.axis_delta(axis, ((along - drag.pointer) / bar.travel) as f32);
                        let position = self.position(axis).unwrap();
                        // Measuring virtual rows can change the range mid-drag. Apply the
                        // new scale only to new motion, never to distance already travelled.
                        if drag.range != position.range() {
                            drag.range = position.range();
                            drag.offset = f64::from(position.offset);
                        }
                        drag.offset += f64::from(change) * f64::from(drag.range);
                        drag.pointer = along;
                        self.drag = Some(drag);
                        EventResult {
                            handled: true,
                            ..self.scroll_axis_to(axis, drag.offset as f32)
                        }
                    }
                    PointerPhase::Move
                        if self
                            .touch_drag
                            .as_ref()
                            .is_some_and(|t| t.pointer == event.properties.id) =>
                    {
                        let both_axes = self.secondary.is_some();
                        let td = self.touch_drag.as_mut().unwrap();
                        let dx = event.position.x - td.start_x;
                        let dy = event.position.y - td.start_y;
                        let (cross, main) = self.axis.orient(dx, dy);
                        if !td.active {
                            if !both_axes && cross.abs() > 6. && cross.abs() > main.abs() {
                                self.touch_drag = None;
                                return EventResult::IGNORED;
                            }
                            if main.abs() < 6. && (!both_axes || cross.abs() < 6.) {
                                return EventResult::IGNORED;
                            }
                            td.active = true;
                            self.wheel_motion = None;
                            self.snap_at = None;
                            td.start_x = event.position.x;
                            td.start_y = event.position.y;
                            return EventResult::HANDLED;
                        }
                        let main_origin = td.start_offset;
                        let cross_origin = td.start_cross_offset;
                        let along = main_origin - self.logical_delta(main as f32);
                        let across =
                            cross_origin - self.axis_delta(self.axis.other(), cross as f32);
                        EventResult {
                            handled: true,
                            ..self.scroll_axes_to(along, across)
                        }
                    }
                    PointerPhase::Up | PointerPhase::Cancel
                        if let Some(drag) = self.drag.take() =>
                    {
                        self.bars.reveal(cx.now);
                        let result = EventResult::REPAINT;
                        if drag.axis == self.axis {
                            self.defer_snap(cx.now, result)
                        } else {
                            result
                        }
                    }
                    PointerPhase::Up | PointerPhase::Cancel
                        if self
                            .touch_drag
                            .as_ref()
                            .is_some_and(|t| t.pointer == event.properties.id) =>
                    {
                        let touch = self.touch_drag.take().unwrap();
                        if !touch.active {
                            EventResult::IGNORED
                        } else if touch.start_offset != self.primary.offset {
                            self.defer_snap(cx.now, EventResult::HANDLED)
                        } else {
                            EventResult::HANDLED
                        }
                    }
                    _ => EventResult::IGNORED,
                }
            }
            _ => EventResult::IGNORED,
        }
    }
}

/// Movement is measured in logical DIPs. Logical RTL offsets have the
/// opposite sign from the wheel, so subtract magnitudes and keep the input sign.
fn unused_delta(input: f64, applied: f32) -> f64 {
    if !input.is_finite() {
        return 0.;
    }
    let remaining = input.abs() - f64::from(applied.abs());
    if applied != 0. && remaining <= f64::from(ScrollWidget::OFFSET_EPSILON) {
        0.
    } else {
        input.signum() * remaining.max(0.)
    }
}
