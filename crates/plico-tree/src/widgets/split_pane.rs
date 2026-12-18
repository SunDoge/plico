//! Resizable panes following MyGO ui/split.go at e577a4d7 (MIT).

mod divider;

use plico::{Direction, SplitAxis};

use crate::{
    BoxConstraints, BoxStyle, DirtyFlags, LayoutCx, Length, NodeId, PaintCx, Point, Scene, Size,
    Ui, Widget, WidgetSpec, widgets::column,
};

pub use plico::widgets::SplitLimits;

use divider::{Divider, DividerSpec};

#[derive(Clone, Copy, PartialEq)]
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

    fn axes(self, size: Size) -> [f32; 2] {
        if self.axis == SplitAxis::Vertical {
            [size.height, size.width]
        } else {
            [size.width, size.height]
        }
    }

    fn size(self, main: f32, cross: f32) -> Size {
        if self.axis == SplitAxis::Vertical {
            Size::new(cross, main)
        } else {
            Size::new(main, cross)
        }
    }

    fn point(self, main: f32) -> Point {
        if self.axis == SplitAxis::Vertical {
            Point::new(0., main)
        } else {
            Point::new(main, 0.)
        }
    }
}

/// Two panes with a controlled divider size.
#[must_use = "call .show(ui, first, second) to render"]
pub struct SplitPane<'a> {
    value: &'a mut f32,
    label: &'a str,
    style: BoxStyle,
    options: Options,
}

pub fn split_pane(value: &mut f32) -> SplitPane<'_> {
    SplitPane {
        value,
        label: "Divider",
        style: BoxStyle::default(),
        options: Options {
            axis: SplitAxis::Horizontal,
            direction: None,
            moving: false,
            percent: false,
            second: false,
            gap: None,
            reset: None,
            limits: SplitLimits::default(),
        },
    }
    .width(Length::Percent(100.))
}

impl<'a> SplitPane<'a> {
    /// During divider animation, move pane text with the pane instead of
    /// rasterizing it at a different subpixel phase on every frame.
    /// The divider is inert until the animation releases its position.
    pub fn moving(mut self, moving: bool) -> Self {
        self.options.moving = moving;
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.style.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.style.height = height.into();
        self
    }

    pub fn fill(self) -> Self {
        self.width(Length::Percent(100.))
            .height(Length::Percent(100.))
    }

    pub fn vertical(mut self) -> Self {
        self.options.axis = SplitAxis::Vertical;
        self
    }

    pub fn percent(mut self) -> Self {
        self.options.percent = true;
        self
    }

    pub fn second(mut self) -> Self {
        self.options.second = true;
        self
    }

    pub fn direction(mut self, direction: Direction) -> Self {
        self.options.direction = Some(direction);
        self
    }

    pub fn limits(mut self, limits: SplitLimits) -> Self {
        self.options.limits = limits;
        self
    }

    /// Reserve a gap instead of drawing a divider line at rest.
    pub fn gap(mut self, gap: f32) -> Self {
        self.options.gap = gap.is_finite().then_some(gap.max(0.));
        self
    }

    /// Restore a size or percentage on double click.
    pub fn reset(mut self, value: f32) -> Self {
        self.options.reset = value.is_finite().then_some(value.max(0.));
        self
    }

    pub fn aria_label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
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
        let space = f32::from(cx.theme().metrics.spacing);
        let max = opts.axes(constraints.max);
        let min = opts.axes(constraints.min);
        let (main, cross) = if opts.axis == SplitAxis::Vertical {
            (self.spec.style.height, self.spec.style.width)
        } else {
            (self.spec.style.width, self.spec.style.height)
        };

        let main = BoxStyle::resolve_axis(main, max[0], max[0]);
        let total = if main.is_finite() {
            main.clamp(min[0], max[0])
        } else {
            let unbounded = BoxConstraints {
                min: Size::ZERO,
                max: opts.size(f32::INFINITY, max[1]),
            };
            let first = opts.axes(cx.layout_child(first, unbounded))[0];
            let second = opts.axes(cx.layout_child(second, unbounded))[0];
            (first + second + gap).max(min[0])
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
        let cross = BoxStyle::resolve_axis(cross, max[1], f32::INFINITY);
        let cross = if cross.is_finite() || min[1] == max[1] {
            cross.clamp(min[1], max[1])
        } else {
            let measure = |cx: &mut LayoutCx<'_>, child, main| {
                opts.axes(cx.layout_child(
                    child,
                    BoxConstraints {
                        min: opts.size(main, 0.),
                        max: opts.size(main, max[1]),
                    },
                ))[1]
            };
            measure(cx, first, leading)
                .max(measure(cx, second, trailing))
                .clamp(min[1], max[1])
        };
        let grip = (space * 1.5).max(gap).min(total);
        let divider_center = if opts.reversed() {
            total - leading - gap * 0.5
        } else {
            leading + gap * 0.5
        };
        let divider_origin = divider_center - grip * 0.5;
        cx.layout_child(first, BoxConstraints::tight(opts.size(leading, cross)));
        cx.layout_child(second, BoxConstraints::tight(opts.size(trailing, cross)));
        cx.layout_child(handle, BoxConstraints::tight(opts.size(grip, cross)));
        let first_origin = if opts.reversed() { total - leading } else { 0. };
        let second_origin = if opts.reversed() {
            total - leading - gap - trailing
        } else {
            leading + gap
        };
        for (child, origin) in [(first, first_origin), (second, second_origin)] {
            let origin = opts.point(origin);
            let rest = if opts.moving { Point::ZERO } else { origin };
            cx.tree.set_child_placement(child, origin, rest);
        }
        cx.place_child(handle, opts.point(divider_origin));
        if let Some(divider) = cx
            .tree
            .pod_mut(handle)
            .widget
            .as_deref_mut()
            .and_then(|widget| widget.as_any_mut().downcast_mut::<Divider>())
        {
            divider.measure(geometry, leading, room, space * 2.5);
        }
        opts.size(total, cross)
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

    crate::impl_widget_any!();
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
        let dirty = if widget.spec != self {
            DirtyFlags::LAYOUT
        } else {
            DirtyFlags::empty()
        };
        widget.spec = self;
        (dirty, ())
    }
}
