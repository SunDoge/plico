//! Shared-track range control following MyGO ui/indicators.go.

use std::{borrow::Cow, cell::Cell, hash::Hash, ops::RangeInclusive, rc::Rc};

use kurbo::Rect;
use plico::NumericRange;
use plico_renderer::{Scene, SemanticNode, SemanticRole, UiEvent};

use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, NodeId, PaintCx, Point,
    Response, Size, Ui, Widget, WidgetSpec, impl_box_style_methods, key::Key, style::BoxStyle,
};

use super::slider_track::{Track, cross_size};

mod interaction;
use interaction::{Drag, Endpoint, ThumbSpec};

type Pending = Rc<Cell<Option<(Endpoint, f64)>>>;

struct RangeWidget {
    label: String,
    style: BoxStyle,
    range: NumericRange,
    pending: Pending,
    thumbs: Option<[NodeId; 2]>,
    drag: Drag,
}

impl Widget for RangeWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(crate::style::FlexDirection::Row)
    }

    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        (self.interactive()).then_some(crate::CursorStyle::Pointer)
    }

    fn interactive(&self) -> bool {
        !self.style.disabled
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let size = self
            .style
            .resolve_size(constraints, 200., cross_size(self.range));
        let rect = Rect::new(0., 0., f64::from(size.width), f64::from(size.height));
        let track = Track::new(rect, false, self.range.tick_count());
        let thumb = track.inset as f32;
        if let Some(thumbs) = self.thumbs {
            for (id, endpoint) in thumbs.into_iter().zip(Endpoint::ALL) {
                let pos = track
                    .center(track.position(self.range.fraction_of(endpoint.value(self.range))));
                cx.layout_child(id, BoxConstraints::tight(Size::new(2. * thumb, 2. * thumb)));
                cx.place_child(id, Point::new(pos.x as f32 - thumb, pos.y as f32 - thumb));
            }
        }
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        Track::new(cx.rect(), false, self.range.tick_count()).paint(cx, scene, self.range);
        cx.paint_children(scene);
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let held = self.drag.held();
        let mut result = self.drag_event(cx, event);
        if self.drag.held() != held {
            result.request_rebuild = true;
        }
        result
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Group;
        node.label = Some(self.label.clone());
        node.disabled = self.style.disabled;
    }

    crate::impl_widget_any!();
}

/// Two independently focusable endpoints on a shared track.
#[must_use = "call .show(ui) to declare the range slider"]
pub struct RangeSlider<'a> {
    label: Cow<'a, str>,
    low: &'a mut f64,
    high: &'a mut f64,
    range: NumericRange,
    style: BoxStyle,
    key: Option<Key>,
}

impl RangeSlider<'_> {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.range.step = if step.is_finite() { step.max(0.) } else { 0. };
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        let label = self.label;
        let before = (*self.low, *self.high);
        let mut range = self.range;
        let lower = if before.0.is_finite() {
            before.0
        } else {
            range.min
        };
        let upper = if before.1.is_finite() {
            before.1
        } else {
            range.max
        };
        range.value = lower.min(upper).clamp(range.min, range.max);
        range.high = Some(lower.max(upper).clamp(range.min, range.max));
        let disabled = self.style.disabled;
        let parent = RangeSpec {
            label: &label,
            style: self.style,
            range,
            key: self.key,
        };
        let (id, (range, pending, held)) = ui.widget(parent);
        let now = ui.now();
        let reduced = ui.display_preferences().reduce_motion;
        let thumbs = ui.with_parent(id, |ui| {
            Endpoint::ALL.map(|endpoint| {
                ui.widget(ThumbSpec::new(
                    &label,
                    range,
                    pending.clone(),
                    endpoint,
                    disabled,
                    (held == Some(endpoint), now, reduced),
                ))
                .0
            })
        });
        if let Some(parent) = ui
            .tree
            .pod_mut(id)
            .widget
            .as_deref_mut()
            .and_then(|widget| widget.as_any_mut().downcast_mut::<RangeWidget>())
        {
            parent.thumbs = Some(thumbs);
        }
        *self.low = range.value;
        *self.high = range.high.unwrap_or(range.value);
        Response {
            changed: before != (*self.low, *self.high),
            enabled: !disabled,
            hovered: ui.is_hovered(id),
            focused: thumbs.into_iter().any(|thumb| ui.is_focused(thumb)),
            ..Response::default()
        }
    }
}

struct RangeSpec<'a> {
    label: &'a str,
    style: BoxStyle,
    range: NumericRange,
    key: Option<Key>,
}

impl WidgetSpec for RangeSpec<'_> {
    type Widget = RangeWidget;
    type Response = (NumericRange, Pending, Option<Endpoint>);

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (RangeWidget, Self::Response) {
        let pending = Rc::new(Cell::new(None));
        (
            RangeWidget {
                label: self.label.into(),
                style: self.style,
                range: self.range,
                pending: pending.clone(),
                thumbs: None,
                drag: Drag::Idle,
            },
            (self.range, pending, None),
        )
    }

    fn update(mut self, widget: &mut RangeWidget) -> (DirtyFlags, Self::Response) {
        if self.style.disabled {
            widget.drag = Drag::Idle;
        }
        if let Some((endpoint, value)) = widget.pending.take()
            && !self.style.disabled
        {
            endpoint.apply(&mut self.range, value);
        }
        let dirty = if widget.range != self.range || widget.style != self.style {
            DirtyFlags::LAYOUT | DirtyFlags::PAINT
        } else {
            DirtyFlags::empty()
        };
        widget.range = self.range;
        widget.style = self.style;
        if widget.label != self.label {
            self.label.clone_into(&mut widget.label);
        }
        (
            dirty,
            (self.range, widget.pending.clone(), widget.drag.held()),
        )
    }
}

/// Declare a range slider. Non-finite or overflowing bounds use 0–1.
pub fn range_slider<'a>(
    label: impl Into<Cow<'a, str>>,
    low: &'a mut f64,
    high: &'a mut f64,
    bounds: RangeInclusive<f64>,
) -> RangeSlider<'a> {
    let (min, max) = bounds.into_inner();
    let (min, max) = if (max - min).is_finite() {
        (min.min(max), min.max(max))
    } else {
        (0., 1.)
    };
    RangeSlider {
        label: label.into(),
        low,
        high,
        range: NumericRange {
            min,
            max,
            value: min,
            high: Some(max),
            step: 0.,
            vertical: false,
            reversed: false,
        },
        style: BoxStyle::default(),
        key: None,
    }
}
