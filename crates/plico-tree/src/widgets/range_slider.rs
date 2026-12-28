//! Shared-track range control following MyGO ui/indicators.go.

use std::{cell::Cell, ops::RangeInclusive, rc::Rc};

use crate::widget::prelude::*;

use plico::NumericRange;

use crate::Point;

use super::slider_track::Track;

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
    crate::widget::impl_taffy_box_style!(Row);

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        (self.interactive()).then_some(CursorStyle::Pointer)
    }

    fn interactive(&self) -> bool {
        !self.style.disabled
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let size = Track::resolve_size(&self.style, constraints, self.range);
        let rect = size.to_rect();
        let track = Track::new(rect, self.range);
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
        Track::new(cx.rect(), self.range).paint(cx, scene, self.range);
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
        node.set_role_and_label(SemanticRole::Group, &self.label);
        node.disabled = self.style.disabled;
    }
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

    plico::builder_setters! {
        key(key: impl Hash) => key = Some(Key::of(key));
        step(step: f64) => range.step = super::slider_track::step_size(step);
    }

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
        let thumbs = ui.with_parent(id, |ui| {
            Endpoint::ALL.map(|endpoint| {
                ui.widget(ThumbSpec {
                    label: &label,
                    range,
                    pending: pending.clone(),
                    endpoint,
                    disabled,
                    held: held == Some(endpoint),
                })
                .0
            })
        });
        if let Some(parent) = ui.tree.pod_mut(id).widget_mut::<RangeWidget>() {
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

leaf_component!(RangeSlider<'_> => Response);

struct RangeSpec<'a> {
    label: &'a str,
    style: BoxStyle,
    range: NumericRange,
    key: Option<Key>,
}

impl WidgetSpec for RangeSpec<'_> {
    crate::widget::keyed_spec!(RangeWidget => (NumericRange, Pending, Option<Endpoint>));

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
        let mut dirty = widget.style.update(self.style);
        dirty |= update_fields!(widget, self, LAYOUT_PAINT => range);
        dirty.update_text(
            &mut widget.label,
            Cow::Borrowed(self.label),
            DirtyFlags::ACCESS,
        );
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
    let bounds = if (bounds.end() - bounds.start()).is_finite() {
        bounds
    } else {
        0. ..=1.
    };
    let mut range = NumericRange::new(0., bounds, 0.);
    range.value = range.min;
    range.high = Some(range.max);
    RangeSlider {
        label: label.into(),
        low,
        high,
        range,
        style: BoxStyle::default(),
        key: None,
    }
}
