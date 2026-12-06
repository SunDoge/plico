//! Owned `slider(...)` controlled numeric widget with pointer drag & keyboard stepping.

use std::borrow::Cow;
use std::hash::Hash;
use std::ops::RangeInclusive;

use kurbo::{Affine, Circle, Rect, Stroke};
use peniko::Fill;
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, UiEvent, corner_shape::corner_shape,
    style::CornerRadii,
};

use crate::{
    impl_box_style_methods,
    key::Key,
    style::{BoxStyle, Color, resolve_color},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Response, Size,
        Widget, WidgetSpec,
    },
};

const THUMB_STROKE: f64 = 1.5;

pub struct SliderWidget {
    pub label: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub style: BoxStyle,
    vertical: bool,
    dragging: bool,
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

    fn track_geometry(&self, rect: Rect) -> (f64, f64, f64, f64) {
        let (length, thickness) = if self.vertical {
            (rect.height(), rect.width())
        } else {
            (rect.width(), rect.height())
        };
        let outline = THUMB_STROKE * 0.5;
        let radius = (length.min(thickness) * 0.5 - outline).clamp(0., 8.);
        let inset = (radius + outline).min(length * 0.5);
        (length, thickness, radius, inset)
    }

    fn pointer_value(&self, rect: Rect, position: plico_renderer::Point) -> f64 {
        let (length, _, _, inset) = self.track_geometry(rect);
        let axis = if self.vertical {
            rect.y1 - position.y
        } else {
            position.x - rect.x0
        };
        if axis <= inset {
            return self.min;
        }
        if axis >= length - inset {
            return self.max;
        }
        let fraction = (axis - inset) / (length - 2. * inset);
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

    fn interactive(&self) -> bool {
        !self.style.disabled
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let [width, height] = if self.vertical {
            [24., 200.]
        } else {
            [200., 24.]
        };
        self.style.resolve_size(constraints, width, height)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let rect = cx.rect();
        let (length, thickness, thumb_r, inset) = self.track_geometry(rect);
        let half_track = thickness.min(4.) * 0.5;
        let center = rect.center();
        let track = |from, to| {
            if self.vertical {
                Rect::new(
                    center.x - half_track,
                    rect.y1 - to,
                    center.x + half_track,
                    rect.y1 - from,
                )
            } else {
                Rect::new(
                    rect.x0 + from,
                    center.y - half_track,
                    rect.x0 + to,
                    center.y + half_track,
                )
            }
        };
        let track_start = inset;
        let track_end = length - inset;
        let frac = if (self.max - self.min).abs() > f64::EPSILON {
            ((self.value - self.min) / (self.max - self.min)).clamp(0., 1.)
        } else {
            0.
        };
        let fill_end = track_start + frac * (track_end - track_start);

        let track_rect = track(track_start, track_end);
        let track_shape = corner_shape(track_rect, CornerRadii::uniform(2.), 0.);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            resolve_color(cx.theme(), Color::Border),
            None,
            &track_shape,
        );

        let active_rect = track(track_start, fill_end);
        if fill_end > track_start {
            let active_shape = corner_shape(active_rect, CornerRadii::uniform(2.), 0.);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                resolve_color(cx.theme(), Color::Accent),
                None,
                &active_shape,
            );
        }

        let thumb_center = if self.vertical {
            (center.x, rect.y1 - fill_end)
        } else {
            (rect.x0 + fill_end, center.y)
        };
        let thumb = Circle::new(thumb_center, thumb_r);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            peniko::Color::WHITE,
            None,
            &thumb,
        );
        scene.stroke(
            &Stroke::new(THUMB_STROKE),
            Affine::IDENTITY,
            resolve_color(
                cx.theme(),
                if cx.focused() {
                    Color::Focus
                } else {
                    Color::Border
                },
            ),
            None,
            &thumb,
        );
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

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        match event {
            UiEvent::Pointer(ev) => match ev.phase {
                PointerPhase::Down if ev.button == Some(PointerButton::Primary) => {
                    cx.focus_self();
                    self.dragging = true;
                    let next = self.pointer_value(cx.rect(), ev.position);
                    self.pending_value = Some(next);
                    EventResult::REBUILD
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
                PointerPhase::Up | PointerPhase::Cancel if self.dragging => {
                    self.dragging = false;
                    EventResult::HANDLED
                }
                _ => EventResult::IGNORED,
            },
            UiEvent::Key(ev) if cx.focused() && ev.phase == KeyPhase::Down => {
                let delta = if self.step > 0. {
                    self.step
                } else {
                    (self.max - self.min) * 0.05
                };
                let next = match ev.key.as_str() {
                    "ArrowRight" | "ArrowUp" => Some(self.clamp_and_step(self.value + delta)),
                    "ArrowLeft" | "ArrowDown" => Some(self.clamp_and_step(self.value - delta)),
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
        if self.step > 0. {
            node.numeric_value_step = Some(self.step);
        }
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
}

impl<'t> Slider<'t> {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = step.max(0.);
        self
    }

    /// Run the track vertically, with larger values toward the top.
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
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
                dragging: false,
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
        if let Some(next) = widget.pending_value.take()
            && !self.style.disabled
            && (next - *self.value).abs() > f64::EPSILON
        {
            *self.value = next;
            changed = true;
        }
        let clamped = (*self.value).clamp(self.min, self.max);
        if (widget.value - clamped).abs() > f64::EPSILON
            || widget.min != self.min
            || widget.max != self.max
            || widget.step != self.step
        {
            widget.value = clamped;
            widget.min = self.min;
            widget.max = self.max;
            widget.step = self.step;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.style != self.style || widget.vertical != self.vertical {
            widget.style = self.style;
            widget.vertical = self.vertical;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.style.disabled {
            widget.dragging = false;
        }
        (
            dirty,
            Response {
                changed,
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
        style: BoxStyle::default(),
    }
}
