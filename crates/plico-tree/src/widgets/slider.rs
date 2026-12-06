//! Owned `slider(...)` controlled numeric widget with pointer drag & keyboard stepping.

use std::any::Any;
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

pub struct SliderWidget {
    pub label: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub style: BoxStyle,
    dragging: bool,
    pending_value: Option<f64>,
}

impl SliderWidget {
    fn clamp_and_step(&self, raw: f64) -> f64 {
        let clamped = raw.clamp(self.min, self.max);
        if self.step > 0. {
            let steps = ((clamped - self.min) / self.step).round();
            (self.min + steps * self.step).clamp(self.min, self.max)
        } else {
            clamped
        }
    }

    fn value_from_x(&self, rect: Rect, x: f64) -> f64 {
        let thumb_r = 8.;
        let track_x0 = rect.x0 + thumb_r;
        let track_w = (rect.width() - thumb_r * 2.).max(1.);
        let frac = ((x - track_x0) / track_w).clamp(0., 1.);
        self.clamp_and_step(self.min + frac * (self.max - self.min))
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
        let w = match self.style.width {
            crate::Length::Px(v) => v,
            crate::Length::Percent(p) if constraints.max.width.is_finite() => {
                constraints.max.width * (p / 100.)
            }
            _ => 200.,
        };
        constraints.constrain(Size::new(w, 24.))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let rect = cx.rect();
        let thumb_r = 8.;
        let track_h = 4.;
        let track_y = rect.y0 + (rect.height() - track_h) * 0.5;
        let track_x0 = rect.x0 + thumb_r;
        let track_x1 = (rect.x1 - thumb_r).max(track_x0);
        let frac = if (self.max - self.min).abs() > f64::EPSILON {
            ((self.value - self.min) / (self.max - self.min)).clamp(0., 1.)
        } else {
            0.
        };
        let fill_x = track_x0 + frac * (track_x1 - track_x0);

        let track_rect = Rect::new(track_x0, track_y, track_x1, track_y + track_h);
        let track_shape = corner_shape(track_rect, CornerRadii::uniform(2.), 0.);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            resolve_color(cx.theme(), Color::Border),
            None,
            &track_shape,
        );

        let active_rect = Rect::new(track_x0, track_y, fill_x, track_y + track_h);
        if active_rect.width() > 0. {
            let active_shape = corner_shape(active_rect, CornerRadii::uniform(2.), 0.);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                resolve_color(cx.theme(), Color::Accent),
                None,
                &active_shape,
            );
        }

        let thumb = Circle::new((fill_x, rect.center().y), thumb_r);
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            peniko::Color::WHITE,
            None,
            &thumb,
        );
        scene.stroke(
            &Stroke::new(1.5),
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

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        match event {
            UiEvent::Pointer(ev) => match ev.phase {
                PointerPhase::Down if ev.button == Some(PointerButton::Primary) => {
                    cx.focus_self();
                    self.dragging = true;
                    let next = self.value_from_x(cx.rect(), ev.position.x);
                    self.pending_value = Some(next);
                    EventResult::REBUILD
                }
                PointerPhase::Move if self.dragging => {
                    let next = self.value_from_x(cx.rect(), ev.position.x);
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

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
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
            || widget.style != self.style
        {
            widget.value = clamped;
            widget.min = self.min;
            widget.max = self.max;
            widget.step = self.step;
            widget.style = self.style;
            dirty |= DirtyFlags::PAINT;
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
        style: BoxStyle::default(),
    }
}
