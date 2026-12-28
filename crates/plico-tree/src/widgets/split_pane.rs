//! Resizable panes following MyGO ui/split.go at e577a4d7 (MIT).

mod divider;

use super::axis::Axis;

use plico::{Direction, SplitAxis};

use crate::widget::prelude::*;
use crate::{Point, widgets::column};

pub use plico::widgets::SplitLimits;

use divider::{Divider, DividerSpec};

#[derive(Clone, Copy, PartialEq, Default)]
struct Options {
    axis: SplitAxis,
    direction: Option<Direction>,
    moving: bool,
    percent: bool,
    second: bool,
    gap: Option<f32>,
    reset: Option<f32>,
    limits: SplitLimits,
}

impl Options {
    fn reversed(self) -> bool {
        self.axis == SplitAxis::Horizontal && self.direction == Some(Direction::Rtl)
    }
}

/// Two panes with a controlled divider size.
#[must_use = "call .show(ui, first, second) to render"]
#[derive(plico::Defaults)]
#[required(value)]
pub struct SplitPane<'a> {
    value: &'a mut f32,
    #[initial("Divider")]
    label: &'a str,
    style: BoxStyle,
    options: Options,
}

pub fn split_pane(value: &mut f32) -> SplitPane<'_> {
    SplitPane::with_defaults(value).width(Length::Percent(100.))
}

impl<'a> SplitPane<'a> {
    plico::builder_setters! {
        /// During divider animation, move pane text with the pane instead of
        /// rasterizing it at a different subpixel phase on every frame.
        /// The divider is inert until the animation releases its position.
        moving(moving: bool) => options.moving = moving;
        width(width: impl Into<Length>) => style.width = width.into();
        height(height: impl Into<Length>) => style.height = height.into();
    }

    pub fn fill(self) -> Self {
        self.width(Length::Percent(100.))
            .height(Length::Percent(100.))
    }

    plico::builder_setters! {
        vertical() => options.axis = SplitAxis::Vertical;
        percent() => options.percent = true;
        second() => options.second = true;
        direction(direction: Direction) => options.direction = Some(direction);
        limits(limits: SplitLimits) => options.limits = limits;
        /// Reserve a gap instead of drawing a divider line at rest.
        gap(gap: f32) => options.gap = gap.is_finite().then_some(gap.max(0.));
        /// Restore a size or percentage on double click.
        reset(value: f32) => options.reset = value.is_finite().then_some(value.max(0.));
        aria_label(label: &'a str) => label = label;
    }

    /// Returns whether user input changed the binding. Passive layout keeps the requested size.
    #[rustfmt::skip]
    pub fn show(
        self,
        ui: &mut Ui<'_>,
        first: impl FnOnce(&mut Ui<'_>),
        second: impl FnOnce(&mut Ui<'_>),
    ) -> bool {
        let mut options = self.options;
        options.direction = options.direction.or_else(|| ui.env::<Direction>().copied());
        let direction = options.direction.unwrap_or(Direction::Ltr);
        let value = *self.value;
        let (_, (), pending) = ui.container(
            SplitSpec {
                options,
                style: self.style,
                value,
            },
            |ui| {
                column().direction(direction).clip(true).show(ui, |ui| ui.provide(direction, first));
                let (_, changed) = ui.widget(DividerSpec {
                    options,
                    label: self.label,
                    value,
                });
                column().direction(direction).clip(true).show(ui, |ui| ui.provide(direction, second));
                changed
            },
        );
        if let Some(pending) = pending {
            *self.value = pending;
            ui.request_rebuild();
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct SplitSpec {
    options: Options,
    style: BoxStyle,
    value: f32,
}

struct SplitWidget {
    spec: SplitSpec,
    children: Option<[NodeId; 3]>,
}

impl Widget for SplitWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.spec.style.to_taffy_flex(crate::FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let children = cx.children();
        let &[first, handle, second] = children.as_slice() else {
            return constraints.min;
        };
        self.children = Some([first, handle, second]);
        let opts = self.spec.options;
        let gap = opts.gap.unwrap_or(1.);
        let metrics = cx.theme().metrics;
        let space = f32::from(metrics.spacing);
        let axis = Axis::from_vertical(opts.axis == SplitAxis::Vertical);
        let max = axis.size(constraints.max);
        let min = axis.size(constraints.min);
        let (cross, main) = axis.orient(self.spec.style.width, self.spec.style.height);
        let size = |main, cross| axis.size(Size::new(cross, main));

        let main = BoxStyle::resolve_axis(main, max.height, max.height);
        let total = if main.is_finite() {
            main.clamp(min.height, max.height)
        } else {
            let unbounded = BoxConstraints {
                min: Size::ZERO,
                max: size(f32::INFINITY, max.width),
            };
            let first = axis.size(cx.layout_child(first, unbounded)).height;
            let second = axis.size(cx.layout_child(second, unbounded)).height;
            (first + second + gap).max(min.height)
        };
        let gap = gap.min(total);
        let room = total - gap;
        let geometry = opts.limits.geometry(
            room,
            self.spec.value,
            opts.percent,
            opts.second,
            // A collapsing pane must be able to travel all the way to zero.
            // Keep explicit pane limits, but omit the drag affordance minimum.
            if opts.moving { 0. } else { space * 10. },
        );
        // Keep the handle reachable even when both minimums exceed the window.
        let leading = geometry.lengths[0].min(room);
        let trailing = geometry.lengths[1].min(room - leading);
        let cross = BoxStyle::resolve_axis(cross, max.width, f32::INFINITY);
        let cross = if cross.is_finite() || min.width == max.width {
            cross.clamp(min.width, max.width)
        } else {
            let measure = |cx: &mut LayoutCx<'_>, child, main| {
                axis.size(cx.layout_child(
                    child,
                    BoxConstraints {
                        min: size(main, 0.),
                        max: size(main, max.width),
                    },
                ))
                .width
            };
            measure(cx, first, leading)
                .max(measure(cx, second, trailing))
                .clamp(min.width, max.width)
        };
        let grip = (space * 1.5).max(gap).min(total);
        let divider_center = if opts.reversed() {
            total - leading - gap * 0.5
        } else {
            leading + gap * 0.5
        };
        let divider_origin = divider_center - grip * 0.5;
        cx.layout_child(first, BoxConstraints::tight(size(leading, cross)));
        cx.layout_child(second, BoxConstraints::tight(size(trailing, cross)));
        cx.layout_child(handle, BoxConstraints::tight(size(grip, cross)));
        let first_origin = if opts.reversed() { total - leading } else { 0. };
        let second_origin = if opts.reversed() {
            total - leading - gap - trailing
        } else {
            leading + gap
        };
        for (child, origin) in [(first, first_origin), (second, second_origin)] {
            let origin = axis.point(0., origin);
            let rest = if opts.moving { Point::ZERO } else { origin };
            cx.tree.set_child_placement(child, origin, rest);
        }
        cx.place_child(handle, axis.point(0., divider_origin));
        if let Some(divider) = cx.tree.pod_mut(handle).widget_mut::<Divider>() {
            divider.measure(geometry, leading, room, opts.axis.step(metrics) as f32);
        }
        size(total, cross)
    }

    fn pointer_priority_children(&self) -> &[NodeId] {
        self.children
            .as_ref()
            .map_or(&[], |children| &children[1..2])
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if let Some([first, handle, second]) = self.children {
            cx.paint_child(first, scene);
            cx.paint_child(second, scene);
            cx.paint_child(handle, scene);
        }
    }
}

impl WidgetSpec for SplitSpec {
    type Widget = SplitWidget;
    type Response = ();

    fn mount(self) -> (SplitWidget, ()) {
        (
            SplitWidget {
                spec: self,
                children: None,
            },
            (),
        )
    }

    fn update(self, widget: &mut SplitWidget) -> (DirtyFlags, ()) {
        let dirty = DirtyFlags::LAYOUT.only_if(widget.spec != self);
        widget.spec = self;
        (dirty, ())
    }
}
