//! Owned `slider(...)` controlled numeric widget with pointer drag & keyboard stepping.

use std::borrow::Cow;
use std::hash::Hash;
use std::ops::RangeInclusive;

use kurbo::Rect;
use plico::NumericRange;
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
    unstyled: bool,
    dragging: bool,
    touch_pending: Option<(f64, f64)>,
    pending_value: Option<f64>,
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
        let track = Track::new(rect, self.vertical, self.range().tick_count());
        let track = if let Some(inset) = self.channel_inset {
            track.with_inset(f64::from(inset))
        } else {
            track
        };
        let fraction = track.fraction(track.offset(position.x, position.y));
        self.clamp_and_step(self.min + fraction * (self.max - self.min))
    }
}

impl Widget for SliderWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(crate::style::FlexDirection::Row)
    }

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
        if self.unstyled {
            return;
        }
        let range = self.range();
        let track = Track::new(cx.rect(), self.vertical, range.tick_count());
        track.paint(cx, scene, range);
        track.paint_thumb(cx, scene, track.position(range.fraction()));
    }

    fn set_numeric_value(&mut self, value: f64) -> EventResult {
        if self.style.disabled || !value.is_finite() {
            return EventResult::IGNORED;
        }
        let value = self.clamp_and_step(value);
        if value == self.value {
            EventResult::HANDLED
        } else {
            self.pending_value = Some(value);
            EventResult::REBUILD
        }
    }

    fn step_numeric_value(&mut self, increase: bool) -> EventResult {
        let step = self.range().increment();
        self.set_numeric_value(self.value + if increase { step } else { -step })
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        match event {
            UiEvent::Pointer(ev) => match ev.phase {
                PointerPhase::Down if ev.button == Some(PointerButton::Primary) => {
                    cx.focus_self();
                    if ev.properties.pointer_type == PointerType::Touch {
                        self.touch_pending = Some((ev.position.x, ev.position.y));
                        EventResult::HANDLED
                    } else {
                        self.dragging = true;
                        let next = self.pointer_value(cx.rect(), ev.position);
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
                        let next = self.pointer_value(cx.rect(), ev.position);
                        self.pending_value = Some(next);
                        return EventResult::REBUILD;
                    }
                    EventResult::IGNORED
                }
                PointerPhase::Move if self.dragging => {
                    let next = self.pointer_value(cx.rect(), ev.position);
                    if (next - self.value).abs() > f64::EPSILON {
                        self.pending_value = Some(next);
                        EventResult::REBUILD
                    } else {
                        EventResult::HANDLED
                    }
                }
                PointerPhase::Up if self.touch_pending.take().is_some() => {
                    let next = self.pointer_value(cx.rect(), ev.position);
                    self.pending_value = Some(next);
                    EventResult::REBUILD
                }
                PointerPhase::Cancel if self.touch_pending.take().is_some() => EventResult::HANDLED,
                PointerPhase::Up | PointerPhase::Cancel if self.dragging => {
                    self.dragging = false;
                    EventResult::REBUILD
                }
                _ => EventResult::IGNORED,
            },
            UiEvent::Key(ev)
                if cx.focused() && ev.phase == KeyPhase::Down && ev.modifiers.is_empty() =>
            {
                let page = ((self.max - self.min) * 0.1).max(self.range().increment());
                let next = match ev.key.as_str() {
                    "ArrowRight" | "ArrowUp" => return self.step_numeric_value(true),
                    "ArrowLeft" | "ArrowDown" => return self.step_numeric_value(false),
                    "PageUp" => Some(self.clamp_and_step(self.value + page)),
                    "PageDown" => Some(self.clamp_and_step(self.value - page)),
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
        node.disabled = self.style.disabled;
    }

    crate::impl_widget_any!();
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
    unstyled: bool,
    retain_value_while_pressed: bool,
}

impl<'t> Slider<'t> {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    /// Keep pointer and keyboard input while the caller supplies its own track and thumb.
    pub fn unstyled(mut self) -> Self {
        self.unstyled = true;
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = step.max(0.);
        self
    }

    /// Keep the thumb under the pointer while an external value updates.
    pub fn retain_value_while_pressed(mut self) -> Self {
        self.retain_value_while_pressed = true;
        self
    }

    /// Run the track vertically, with larger values toward the top.
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// Set the pointer channel inset for a custom slider track.
    pub fn channel_inset(mut self, inset: f32) -> Self {
        self.channel_inset = Some(inset);
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        let (id, mut resp) = ui.widget(self);
        resp.hovered = ui.is_hovered(id);
        resp.focused = ui.is_focused(id);
        resp
    }
}

impl WidgetSpec for Slider<'_> {
    type Widget = SliderWidget;
    type Response = Response;

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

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
                unstyled: self.unstyled,
                dragging: false,
                touch_pending: None,
                pending_value: None,
            },
            Response {
                enabled,
                ..Response::default()
            },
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
        if widget.style != self.style || widget.vertical != self.vertical {
            widget.style = self.style;
            widget.vertical = self.vertical;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        widget.channel_inset = self.channel_inset;
        if widget.unstyled != self.unstyled {
            widget.unstyled = self.unstyled;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.style.disabled {
            widget.dragging = false;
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
        unstyled: false,
        retain_value_while_pressed: false,
        style: BoxStyle::default(),
    }
}
