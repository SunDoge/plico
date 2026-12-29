//! Owned `slider(...)` controlled numeric widget with pointer drag & keyboard stepping.

mod pages;
pub use pages::{PageControl, page_control};
use std::ops::RangeInclusive;

use crate::widget::prelude::*;

use plico::NumericRange;
use plico_renderer::PointerType;

use super::color_picker::Channel;
use super::slider_track::{ThumbMotion, Track, cross_size};

type ChannelPaint = fn(&PaintCx<'_>, &mut Scene, Channel, f64, f32);

// Bind optional painters at construction so a plain slider never links the
// color picker or page indicator. Each variant binds one fixed implementation.
#[derive(Default, Clone, Copy)]
enum Face {
    #[default]
    Track,
    Unstyled,
    Pages(pages::Dots, fn(pages::Dots, &PaintCx<'_>, &mut Scene, f64)),
    Channel(Channel, ChannelPaint),
}

impl Face {
    fn press_feedback(self) -> EventResult {
        match self {
            Self::Channel(..) => EventResult::REPAINT,
            _ => EventResult::HANDLED,
        }
    }
}

#[derive(Default)]
pub struct SliderWidget {
    pub label: String,
    pub range: NumericRange,
    pub style: BoxStyle,
    channel_inset: Option<f32>,
    grab_width: Option<f32>,
    face: Face,
    dragging: bool,
    drag_anchor: Option<DragAnchor>,
    touch_pending: Option<(f64, f64)>,
    pending_value: Option<f64>,
    press_motion: ThumbMotion,
}

struct DragAnchor {
    origin: f64,
    fraction: f64,
    length: f64,
}

impl SliderWidget {
    fn pointer_value(&self, rect: Rect, position: plico_renderer::Point) -> f64 {
        if let Face::Pages(dots, _) = self.face {
            return dots.value_at(rect, position.x, self.range.value);
        }
        if let Some(anchor) = &self.drag_anchor {
            let delta = self.pointer_axis(position) - anchor.origin;
            return self.range.normalize(
                self.range
                    .value_at_fraction(anchor.fraction + delta / anchor.length),
            );
        }
        let track = Track::new(rect, self.range);
        let track = if let Some(inset) = self.channel_inset {
            track.with_inset(f64::from(inset))
        } else {
            track
        };
        let fraction = track.fraction(track.offset(position.x, position.y));
        self.range.normalize(self.range.value_at_fraction(fraction))
    }

    fn pointer_axis(&self, position: plico_renderer::Point) -> f64 {
        if self.range.vertical {
            -position.y
        } else {
            position.x
        }
    }

    fn start_pointer(&mut self, rect: Rect, position: plico_renderer::Point) -> f64 {
        let track = Track::new(rect, self.range);
        if let Some(width) = self.grab_width
            && track.length > 0.
        {
            let coordinate = track.offset(position.x, position.y);
            let fraction = self.range.fraction();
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
    fn focus_only_on_semantic_click(&self) -> bool {
        !matches!(self.face, Face::Channel(..))
    }

    crate::widget::impl_taffy_box_style!(Row);

    fn focusable(&self) -> bool {
        !self.style.disabled
    }

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        (self.interactive()).then_some(CursorStyle::Pointer)
    }

    fn interactive(&self) -> bool {
        !self.style.disabled
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        Track::resolve_size(&self.style, constraints, self.range)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let range = self.range;
        match self.face {
            Face::Unstyled => {}
            Face::Pages(dots, paint) => paint(dots, cx, scene, range.value),
            Face::Channel(channel, paint) => {
                let growth = self.press_motion.sample(cx.pressed(), cx) as f32;
                paint(cx, scene, channel, range.fraction(), 1. + 0.2 * growth);
            }
            Face::Track => {
                let track = Track::new(cx.rect(), range);
                track.paint(cx, scene, range);
                let held = self.press_motion.sample(self.dragging, cx);
                track.paint_thumb(cx, scene, track.position(range.fraction()), held);
            }
        }
    }

    fn set_numeric_value(&mut self, value: f64) -> EventResult {
        if self.style.disabled || !value.is_finite() {
            return EventResult::IGNORED;
        }
        let value = self.range.normalize(value);
        if value == self.pending_value.unwrap_or(self.range.value) {
            EventResult::HANDLED
        } else {
            self.pending_value = Some(value);
            EventResult::REBUILD
        }
    }

    fn step_numeric_value(&mut self, increase: bool) -> EventResult {
        let step = self.range.increment();
        let current = self.pending_value.unwrap_or(self.range.value);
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
                            self.face.press_feedback()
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
                        let (main, cross) = if self.range.vertical {
                            (dy, dx)
                        } else {
                            (dx, dy)
                        };
                        if cross.abs() > 8. && cross.abs() > main.abs() {
                            self.touch_pending = None;
                            return EventResult::IGNORED;
                        }
                        if main.abs() > 8. {
                            self.touch_pending = None;
                            self.dragging = true;
                            let start = plico_renderer::Point::new(sx, sy);
                            self.start_pointer(cx.rect(), start);
                            self.pending_value = Some(self.pointer_value(cx.rect(), ev.position));
                            return EventResult::REBUILD;
                        }
                        EventResult::IGNORED
                    }
                    PointerPhase::Move if self.dragging => {
                        let next = self.pointer_value(cx.rect(), ev.position);
                        if (next - self.pending_value.unwrap_or(self.range.value)).abs()
                            > f64::EPSILON
                        {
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
                        self.face.press_feedback()
                    }
                    PointerPhase::Up | PointerPhase::Cancel if self.dragging => {
                        self.dragging = false;
                        self.drag_anchor = None;
                        EventResult::REBUILD
                    }
                    _ => EventResult::IGNORED,
                }
            }
            UiEvent::Key(ev) if cx.focused() && ev.is_plain_press() => {
                let range = self.range;
                let current = self.pending_value.unwrap_or(self.range.value);
                let page = ((self.range.max - self.range.min) * 0.1).max(range.increment());
                self.pending_value = Some(match ev.key.as_str() {
                    "PageUp" => range.normalize(current + page),
                    "PageDown" => range.normalize(current - page),
                    "Home" => self.range.min,
                    "End" => self.range.max,
                    key => {
                        return super::discrete_control::adjust(
                            key,
                            range,
                            matches!(self.face, Face::Pages(dots, _) if dots.rtl),
                            self,
                        );
                    }
                });
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.set_role_and_label(SemanticRole::Slider, &self.label);
        node.set_numeric_range(
            self.range.value,
            self.range.min..=self.range.max,
            Some(self.range.increment()),
        );
        node.states.slider_vertical = Some(self.range.vertical);
        node.disabled = self.style.disabled;
    }
}

/// Owned controlled slider builder.
#[must_use = "call .show(ui) to render"]
#[derive(plico::Defaults)]
#[required(label, value, range)]
pub struct Slider<'t> {
    key: Option<Key>,
    label: Cow<'t, str>,
    value: &'t mut f64,
    range: NumericRange,
    style: BoxStyle,
    channel_inset: Option<f32>,
    grab_width: Option<f32>,
    face: Face,
    retain_value_while_pressed: bool,
}

impl<'t> Slider<'t> {
    impl_box_style_methods!(style);

    plico::builder_setters! {
        key(key: impl Hash) => key = Some(Key::of(key));
        /// Keep pointer and keyboard input while the caller supplies its own track and thumb.
        unstyled() => face = Face::Unstyled;
        step(step: f64) => range.step = super::slider_track::step_size(step);
        /// Keep the thumb under the pointer while an external value updates.
        retain_value_while_pressed() => retain_value_while_pressed = true;
        /// Run the track vertically, with larger values toward the top.
        vertical(vertical: bool) => range.vertical = vertical;
        /// Set the pointer channel inset for a custom slider track.
        channel_inset(inset: f32) => channel_inset = Some(inset);
        /// Enable a custom thumb grab zone and map dragging to the full track.
        grab_width(width: f32) => grab_width = (width.is_finite() && width > 0.).then_some(width);
    }

    pub(super) fn color_channel(mut self, track: Channel, paint: ChannelPaint) -> Self {
        self.face = Face::Channel(track, paint);
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        let (id, mut resp) = ui.widget(self);
        resp.sync_interaction(ui, id);
        resp
    }
}

leaf_component!(Slider<'_> => Response);

impl WidgetSpec for Slider<'_> {
    crate::widget::keyed_spec!(SliderWidget => Response);

    fn mount(self) -> (Self::Widget, Self::Response) {
        let enabled = !self.style.disabled;
        (
            SliderWidget {
                label: self.label.into_owned(),
                range: self.range,
                style: self.style,
                channel_inset: self.channel_inset,
                grab_width: self.grab_width,
                face: self.face,
                ..Default::default()
            },
            Response::idle(enabled),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let mut changed = false;
        dirty.update_text(&mut widget.label, self.label, DirtyFlags::ACCESS);
        let input = widget.pending_value.take();
        if let Some(next) = input
            && !self.style.disabled
            && (next - *self.value).abs() > f64::EPSILON
        {
            *self.value = next;
            changed = true;
        }
        let value = if self.retain_value_while_pressed && widget.dragging && input.is_none() {
            widget.range.value
        } else {
            *self.value
        };
        let mut range = self.range;
        range.value = value.clamp(range.min, range.max);
        let previous = widget.range;
        if previous.vertical != range.vertical {
            widget.range.vertical = range.vertical;
            dirty |= DirtyFlags::LAYOUT_PAINT;
        }
        if (previous.value - range.value).abs() > f64::EPSILON
            || previous.min != range.min
            || previous.max != range.max
            || previous.step != range.step
        {
            widget.range = range;
            dirty |= DirtyFlags::PAINT;
            dirty |= DirtyFlags::LAYOUT.only_if(cross_size(range) != cross_size(previous));
        }
        dirty |= widget.style.update(self.style);
        widget.channel_inset = self.channel_inset;
        widget.grab_width = self.grab_width;
        dirty |= match (widget.face, self.face) {
            (Face::Pages(old, _), Face::Pages(new, _)) => DirtyFlags::PAINT.only_if(old != new),
            (Face::Channel(old, _), Face::Channel(new, _)) => DirtyFlags::PAINT.only_if(old != new),
            (Face::Track, Face::Track) | (Face::Unstyled, Face::Unstyled) => DirtyFlags::empty(),
            _ => {
                widget.press_motion = ThumbMotion::default();
                DirtyFlags::PAINT
            }
        };
        widget.face = self.face;
        if widget.style.disabled {
            widget.dragging = false;
            widget.drag_anchor = None;
            widget.touch_pending = None;
            widget.press_motion = ThumbMotion::default();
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
    let mut range = NumericRange::new(*value, range, 0.);
    range.value = (*value).clamp(range.min, range.max);
    Slider::with_defaults(label.into(), value, range)
}
