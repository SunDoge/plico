//! Owned `slider(...)` controlled numeric widget with pointer drag & keyboard stepping.

mod pages;
pub use pages::{PageControl, page_control};
use std::hash::Hash;
use std::ops::RangeInclusive;
use std::{borrow::Cow, cell::RefCell, time::Duration};

use kurbo::Rect;
use plico::{Animation, Easing, NumericRange, ValueChannel};
use plico_renderer::{KeyPhase, PointerButton, PointerPhase, PointerType, Scene, UiEvent};

use super::slider_track::{Track, cross_size};

use crate::{
    impl_box_style_methods,
    key::Key,
    style::BoxStyle,
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Response, Size,
        Widget, WidgetSpec,
    },
};

pub struct SliderWidget {
    pub label: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub style: BoxStyle,
    vertical: bool,
    channel_inset: Option<f32>,
    grab_width: Option<f32>,
    unstyled: bool,
    pages: Option<pages::Dots>,
    dragging: bool,
    drag_anchor: Option<DragAnchor>,
    touch_pending: Option<(f64, f64)>,
    pending_value: Option<f64>,
    press_motion: RefCell<Option<Box<ValueChannel>>>,
}

struct DragAnchor {
    origin: f64,
    fraction: f64,
    length: f64,
}

impl SliderWidget {
    fn clamp_and_step(&self, raw: f64) -> f64 {
        let clamped = raw.clamp(self.min, self.max);
        if self.step > 0. && clamped > self.min && clamped < self.max {
            let steps = ((clamped - self.min) / self.step).round();
            (self.min + steps * self.step).clamp(self.min, self.max)
        } else {
            clamped
        }
    }

    // MyGO ui/widgets.go at e577a4d76f94326295a74b8d543c10faebe784f0 (MIT).
    fn held(&self, cx: &mut PaintCx<'_>) -> f64 {
        let target = f32::from(self.dragging);
        let mut motion = self.press_motion.borrow_mut();
        if target == 0. && motion.is_none() {
            return 0.;
        }
        let now = cx.now();
        let channel = motion.get_or_insert_with(|| Box::new(ValueChannel::new(0., now)));
        let (value, active) = channel.sample(
            now,
            target,
            Animation::tween(Duration::from_millis(150), Easing::EaseOut),
            cx.display_preferences().reduce_motion,
        );
        if active {
            cx.repaint_next_frame();
        } else if target == 0. {
            *motion = None;
        }
        f64::from(value)
    }

    fn range(&self) -> NumericRange {
        NumericRange {
            min: self.min,
            max: self.max,
            value: self.value,
            high: None,
            step: self.step,
            vertical: self.vertical,
            reversed: false,
        }
    }

    fn pointer_value(&self, rect: Rect, position: plico_renderer::Point) -> f64 {
        if let Some(dots) = self.pages {
            return dots.value_at(rect, position.x, self.value);
        }
        if let Some(anchor) = &self.drag_anchor {
            let delta = self.pointer_axis(position) - anchor.origin;
            return self.clamp_and_step(
                self.min + (anchor.fraction + delta / anchor.length) * (self.max - self.min),
            );
        }
        let track = Track::new(rect, self.vertical, self.range().tick_count());
        let track = if let Some(inset) = self.channel_inset {
            track.with_inset(f64::from(inset))
        } else {
            track
        };
        let fraction = track.fraction(track.offset(position.x, position.y));
        self.clamp_and_step(self.min + fraction * (self.max - self.min))
    }

    fn pointer_axis(&self, position: plico_renderer::Point) -> f64 {
        if self.vertical {
            -position.y
        } else {
            position.x
        }
    }

    fn start_pointer(&mut self, rect: Rect, position: plico_renderer::Point) -> f64 {
        let track = Track::new(rect, self.vertical, self.range().tick_count());
        if let Some(width) = self.grab_width
            && track.length > 0.
        {
            let coordinate = track.offset(position.x, position.y);
            let fraction = self.range().fraction();
            let half = (f64::from(width) * 0.5).min(track.length * 0.5);
            let center = (fraction * track.length).clamp(half, track.length - half);
            let fraction = if (coordinate - center).abs() <= half {
                fraction
            } else {
                (coordinate / track.length).clamp(0., 1.)
            };
            self.drag_anchor = Some(DragAnchor {
                origin: self.pointer_axis(position),
                fraction,
                length: track.length,
            });
        }
        self.pointer_value(rect, position)
    }
}

impl Widget for SliderWidget {
    crate::widget::capabilities!(focus_only_on_semantic_click = true);

    crate::widget::impl_taffy_box_style!(Row);

    fn focusable(&self) -> bool {
        !self.style.disabled
    }

    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        (self.interactive()).then_some(crate::CursorStyle::Pointer)
    }

    fn interactive(&self) -> bool {
        !self.style.disabled
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let cross = cross_size(self.range());
        let [width, height] = if self.vertical {
            [cross, 200.]
        } else {
            [200., cross]
        };
        self.style.resolve_size(constraints, width, height)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if let Some(dots) = self.pages {
            dots.paint(cx, scene, self.value);
            return;
        }
        if self.unstyled {
            return;
        }
        let range = self.range();
        let track = Track::new(cx.rect(), self.vertical, range.tick_count());
        track.paint(cx, scene, range);
        let held = self.held(cx);
        track.paint_thumb(cx, scene, track.position(range.fraction()), held);
    }

    fn set_numeric_value(&mut self, value: f64) -> EventResult {
        if self.style.disabled || !value.is_finite() {
            return EventResult::IGNORED;
        }
        let value = self.clamp_and_step(value);
        if value == self.pending_value.unwrap_or(self.value) {
            EventResult::HANDLED
        } else {
            self.pending_value = Some(value);
            EventResult::REBUILD
        }
    }

    fn step_numeric_value(&mut self, increase: bool) -> EventResult {
        let step = self.range().increment();
        let current = self.pending_value.unwrap_or(self.value);
        self.set_numeric_value(current + if increase { step } else { -step })
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        match event {
            UiEvent::Pointer(ev) if ev.position.x.is_finite() && ev.position.y.is_finite() => {
                match ev.phase {
                    PointerPhase::Down if ev.button == Some(PointerButton::Primary) => {
                        cx.focus_self();
                        if ev.properties.pointer_type == PointerType::Touch {
                            self.touch_pending = Some((ev.position.x, ev.position.y));
                            EventResult::HANDLED
                        } else {
                            self.dragging = true;
                            let next = self.start_pointer(cx.rect(), ev.position);
                            self.pending_value = Some(next);
                            EventResult::REBUILD
                        }
                    }
                    PointerPhase::Move if let Some((sx, sy)) = self.touch_pending => {
                        let dx = ev.position.x - sx;
                        let dy = ev.position.y - sy;
                        let (main, cross) = if self.vertical { (dy, dx) } else { (dx, dy) };
                        if cross.abs() > 8. && cross.abs() > main.abs() {
                            self.touch_pending = None;
                            return EventResult::IGNORED;
                        }
                        if main.abs() > 8. {
                            self.touch_pending = None;
                            self.dragging = true;
                            let start = plico_renderer::Point { x: sx, y: sy };
                            self.start_pointer(cx.rect(), start);
                            self.pending_value = Some(self.pointer_value(cx.rect(), ev.position));
                            return EventResult::REBUILD;
                        }
                        EventResult::IGNORED
                    }
                    PointerPhase::Move if self.dragging => {
                        let next = self.pointer_value(cx.rect(), ev.position);
                        if (next - self.pending_value.unwrap_or(self.value)).abs() > f64::EPSILON {
                            self.pending_value = Some(next);
                            EventResult::REBUILD
                        } else {
                            EventResult::HANDLED
                        }
                    }
                    PointerPhase::Up if self.touch_pending.take().is_some() => {
                        let next = self.start_pointer(cx.rect(), ev.position);
                        self.drag_anchor = None;
                        self.pending_value = Some(next);
                        EventResult::REBUILD
                    }
                    PointerPhase::Cancel if self.touch_pending.take().is_some() => {
                        EventResult::HANDLED
                    }
                    PointerPhase::Up | PointerPhase::Cancel if self.dragging => {
                        self.dragging = false;
                        self.drag_anchor = None;
                        EventResult::REBUILD
                    }
                    _ => EventResult::IGNORED,
                }
            }
            UiEvent::Key(ev)
                if cx.focused() && ev.phase == KeyPhase::Down && ev.modifiers.is_empty() =>
            {
                let page = ((self.max - self.min) * 0.1).max(self.range().increment());
                let current = self.pending_value.unwrap_or(self.value);
                let next = match ev.key.as_str() {
                    "ArrowRight" | "ArrowLeft" if self.pages.is_some_and(|p| p.rtl) => {
                        return self.step_numeric_value(ev.key == "ArrowLeft");
                    }
                    "ArrowRight" | "ArrowUp" => return self.step_numeric_value(true),
                    "ArrowLeft" | "ArrowDown" => return self.step_numeric_value(false),
                    "PageUp" => Some(self.clamp_and_step(current + page)),
                    "PageDown" => Some(self.clamp_and_step(current - page)),
                    "Home" => Some(self.min),
                    "End" => Some(self.max),
                    _ => None,
                };
                if let Some(v) = next {
                    self.pending_value = Some(v);
                    return EventResult::REBUILD;
                }
                EventResult::IGNORED
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &crate::AccessCx<'_>, node: &mut plico_renderer::SemanticNode) {
        node.role = plico_renderer::SemanticRole::Slider;
        node.label = Some(self.label.clone());
        node.numeric_value = Some(self.value);
        node.min_numeric_value = Some(self.min);
        node.max_numeric_value = Some(self.max);
        node.numeric_value_step = Some(self.range().increment());
        node.states.slider_vertical = Some(self.vertical);
        node.disabled = self.style.disabled;
    }
}

/// Owned controlled slider builder.
#[must_use = "call .show(ui) to render"]
pub struct Slider<'t> {
    key: Option<Key>,
    label: Cow<'t, str>,
    value: &'t mut f64,
    min: f64,
    max: f64,
    step: f64,
    style: BoxStyle,
    vertical: bool,
    channel_inset: Option<f32>,
    grab_width: Option<f32>,
    unstyled: bool,
    pages: Option<pages::Dots>,
    retain_value_while_pressed: bool,
}

impl<'t> Slider<'t> {
    impl_box_style_methods!(style);

    plico::builder_setters! {
        key(key: impl Hash) => key = Some(Key::of(key));
        /// Keep pointer and keyboard input while the caller supplies its own track and thumb.
        unstyled() => unstyled = true;
        step(step: f64) => step = step.max(0.);
        /// Keep the thumb under the pointer while an external value updates.
        retain_value_while_pressed() => retain_value_while_pressed = true;
        /// Run the track vertically, with larger values toward the top.
        vertical(vertical: bool);
        /// Set the pointer channel inset for a custom slider track.
        channel_inset(inset: f32) => channel_inset = Some(inset);
        /// Enable a custom thumb grab zone and map dragging to the full track.
        grab_width(width: f32) => grab_width = (width.is_finite() && width > 0.).then_some(width);
    }

    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        let (id, mut resp) = ui.widget(self);
        resp.hovered = ui.is_hovered(id);
        resp.focused = ui.is_focused(id);
        resp
    }
}

impl WidgetSpec for Slider<'_> {
    crate::widget::keyed_spec!(SliderWidget => Response);

    fn mount(self) -> (Self::Widget, Self::Response) {
        let enabled = !self.style.disabled;
        (
            SliderWidget {
                label: self.label.into_owned(),
                value: (*self.value).clamp(self.min, self.max),
                min: self.min,
                max: self.max,
                step: self.step,
                style: self.style,
                vertical: self.vertical,
                channel_inset: self.channel_inset,
                grab_width: self.grab_width,
                unstyled: self.unstyled,
                pages: self.pages,
                dragging: false,
                drag_anchor: None,
                touch_pending: None,
                pending_value: None,
                press_motion: RefCell::new(None),
            },
            Response::idle(enabled),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let mut changed = false;
        if widget.label != self.label {
            widget.label = self.label.into_owned();
            dirty |= DirtyFlags::ACCESS;
        }
        let input = widget.pending_value.take();
        if let Some(next) = input
            && !self.style.disabled
            && (next - *self.value).abs() > f64::EPSILON
        {
            *self.value = next;
            changed = true;
        }
        let value = if self.retain_value_while_pressed && widget.dragging && input.is_none() {
            widget.value
        } else {
            *self.value
        };
        let clamped = value.clamp(self.min, self.max);
        if (widget.value - clamped).abs() > f64::EPSILON
            || widget.min != self.min
            || widget.max != self.max
            || widget.step != self.step
        {
            let old_cross = cross_size(widget.range());
            widget.value = clamped;
            widget.min = self.min;
            widget.max = self.max;
            widget.step = self.step;
            dirty |= DirtyFlags::PAINT;
            if cross_size(widget.range()) != old_cross {
                dirty |= DirtyFlags::LAYOUT;
            }
        }
        if crate::widget::update_fields!(widget, self, style, vertical) {
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        widget.channel_inset = self.channel_inset;
        widget.grab_width = self.grab_width;
        if crate::widget::update_fields!(widget, self, pages) {
            dirty |= DirtyFlags::PAINT;
        }
        if widget.unstyled != self.unstyled {
            widget.unstyled = self.unstyled;
            *widget.press_motion.get_mut() = None;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.style.disabled {
            widget.dragging = false;
            widget.drag_anchor = None;
            widget.touch_pending = None;
            *widget.press_motion.get_mut() = None;
        }
        (
            dirty,
            Response {
                changed,
                pressed: widget.dragging,
                enabled: !self.style.disabled,
                ..Response::default()
            },
        )
    }
}

/// Declare a controlled numeric slider.
#[inline]
pub fn slider<'t>(
    label: impl Into<Cow<'t, str>>,
    value: &'t mut f64,
    range: RangeInclusive<f64>,
) -> Slider<'t> {
    let (min, max) = (*range.start(), *range.end());
    Slider {
        key: None,
        label: label.into(),
        value,
        min,
        max,
        step: 0.,
        vertical: false,
        channel_inset: None,
        grab_width: None,
        unstyled: false,
        pages: None,
        retain_value_while_pressed: false,
        style: BoxStyle::default(),
    }
}
