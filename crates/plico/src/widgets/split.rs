//! Split geometry and input follow MyGO ui/split.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use crate::prelude::*;
use crate::{Key, Layout, WidgetRole};

/// Which dimension the divider moves along.
#[doc(hidden)]
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

impl SplitAxis {
    pub fn step(self, metrics: crate::Metrics) -> f64 {
        f64::from(metrics.spacing) * 2.5
    }
    fn vertical(self) -> bool {
        self == Self::Vertical
    }
}

/// Optional logical-pixel bounds for the leading/top and trailing/bottom panes.
/// Zero leaves a bound unspecified.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SplitLimits {
    pub first_min: f32,
    pub first_max: f32,
    pub second_min: f32,
    pub second_max: f32,
}

#[derive(Clone, Copy)]
struct PaneBounds {
    min: f32,
    max: f32,
}

impl PaneBounds {
    fn new(min: f32, max: f32) -> Self {
        Self {
            min,
            max: if max > 0. {
                max.max(min)
            } else {
                f32::INFINITY
            },
        }
    }
}

/// Shared split geometry for retained and immediate widget front ends.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub struct SplitGeometry {
    pub lengths: [f32; 2],
    pub minimum: f32,
    pub maximum: f32,
    bounds: [PaneBounds; 2],
    room: f32,
    percent: bool,
    sized_second: bool,
    min_pane: f32,
}

impl SplitLimits {
    #[doc(hidden)]
    pub fn geometry(
        self,
        room: f32,
        value: f32,
        percent: bool,
        sized_second: bool,
        min_pane: f32,
    ) -> SplitGeometry {
        let limits = self;
        let requested = if percent {
            nonnegative(value).min(100.) * room / 100.
        } else {
            nonnegative(value)
        };
        // Unconstrained pixel splits may author a narrower sized pane.
        let sized_min = if !percent && limits == SplitLimits::default() {
            requested.min(min_pane)
        } else {
            min_pane
        };
        let bounds = [
            PaneBounds::new(
                limits
                    .first_min
                    .max(if sized_second { min_pane } else { sized_min }),
                limits.first_max,
            ),
            PaneBounds::new(
                limits
                    .second_min
                    .max(if sized_second { sized_min } else { min_pane }),
                limits.second_max,
            ),
        ];
        let lengths = pane_lengths(room, requested, sized_second, bounds);
        let movement_minimum = bounds.map(|bound| bound.min.max(min_pane));
        let minimum = movement_minimum[0]
            .max(room - bounds[1].max)
            .min(bounds[0].max);
        let maximum = (room - movement_minimum[1]).min(bounds[0].max).max(minimum);
        SplitGeometry {
            lengths,
            minimum,
            maximum,
            bounds,
            room,
            percent,
            sized_second,
            min_pane,
        }
    }
}

impl SplitGeometry {
    #[doc(hidden)]
    pub fn binding(self, position: f32) -> Option<f32> {
        if self.percent && self.room <= 0. {
            return None;
        }
        let leading = position.clamp(self.minimum, self.maximum);
        let chosen = if self.sized_second {
            self.room - leading
        } else {
            leading
        };
        Some(if self.percent {
            (chosen * 100. / self.room).clamp(0., 100.)
        } else {
            chosen.max(0.)
        })
    }

    #[doc(hidden)]
    pub fn reset(self, value: f32) -> f32 {
        if self.percent {
            nonnegative(value).min(100.)
        } else {
            let bound = self.bounds[usize::from(self.sized_second)];
            nonnegative(value).clamp(bound.min.max(self.min_pane), bound.max.max(self.min_pane))
        }
    }
}

#[must_use = "call panes to declare the split"]
pub struct SplitPane<'u, 'e, 'v> {
    layout: Layout<'u, 'e>,
    value: &'v mut f32,
    axis: SplitAxis,
    percent: bool,
    second: bool,
    limits: SplitLimits,
    gap: Option<f32>,
    reset: Option<f32>,
    direction: Direction,
}

/// Configure a split pane while keeping its controlled size in application state.
/// The default value is the first pane's width in logical pixels.
#[track_caller]
pub fn split_pane<'u, 'e, 'v>(
    cx: &'u mut UiContext<'e>,
    value: &'v mut f32,
) -> SplitPane<'u, 'e, 'v> {
    let direction = cx.inherited.layout.direction;
    SplitPane {
        layout: row(cx),
        value,
        axis: SplitAxis::Horizontal,
        percent: false,
        second: false,
        limits: SplitLimits::default(),
        gap: None,
        reset: None,
        direction,
    }
}

impl ImplicitKey for SplitPane<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.layout.key_of()
    }

    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

impl SplitPane<'_, '_, '_> {
    /// Place the first pane above the second.
    pub fn vertical(mut self) -> Self {
        self.axis = SplitAxis::Vertical;
        self
    }

    /// Use a percentage of the space available to both panes.
    pub fn percent(mut self) -> Self {
        self.percent = true;
        self
    }

    /// Bind the trailing or bottom pane's size.
    pub fn second(mut self) -> Self {
        self.second = true;
        self
    }

    pub fn limits(mut self, limits: SplitLimits) -> Self {
        self.limits = limits;
        self
    }

    /// Add an unpainted space between the panes. Zero makes them flush.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(nonnegative(gap));
        self
    }

    /// Restore this value on a divider double click, in the binding's unit.
    pub fn reset(mut self, value: f32) -> Self {
        self.reset = Some(nonnegative(value));
        self
    }

    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.layout = self.layout.width(width);
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.layout = self.layout.height(height);
        self
    }

    /// Fill the available width and height of a bounded parent.
    pub fn fill(self) -> Self {
        self.width(Length::Percent(100.))
            .height(Length::Percent(100.))
    }

    /// Lay out both panes. Returns whether pointer, keyboard or accessibility
    /// input changed the binding. Passive layout clamping preserves the binding.
    pub fn panes(
        self,
        first: impl FnOnce(&mut UiContext),
        second: impl FnOnce(&mut UiContext),
    ) -> bool {
        let SplitPane {
            layout,
            value,
            axis,
            percent,
            second: sized_second,
            limits,
            gap,
            reset,
            direction,
        } = self;
        let vertical = axis.vertical();
        let before = value.to_bits();
        layout
            .flex_direction(if vertical {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            })
            .direction(direction)
            .align(Align::Stretch)
            .children(|cx| {
                let spacing = f32::from(cx.theme().metrics.spacing);
                let min_pane = spacing * 10.;
                let gap_width = gap.unwrap_or(1.);
                let grip = (spacing * 1.5).max(gap_width);
                let overlap = (grip - gap_width) * 0.5;
                let measured = cx.layout_size().map(|size| size[usize::from(vertical)]);
                let total = measured.unwrap_or(cx.viewport_size()[usize::from(vertical)]);
                let room = (total - gap_width).max(0.);
                let geometry = limits.geometry(room, *value, percent, sized_second, min_pane);
                let SplitGeometry {
                    lengths,
                    bounds,
                    minimum,
                    maximum,
                    ..
                } = geometry;
                // Report the observed divider even when an authored size is
                // smaller than the interaction floor.
                let mut position = f64::from(lengths[0]);

                pane(cx, axis, lengths[0], bounds[0], sized_second).children(first);
                let mut reset_requested = false;
                let divider = cx.value_control_with(
                    "Divider",
                    &mut position,
                    f64::from(minimum.min(lengths[0]))..=f64::from(maximum.max(lengths[0])),
                    0.,
                    WidgetRole::Separator,
                    if vertical {
                        FlexDirection::Column
                    } else {
                        FlexDirection::Row
                    },
                    |mut style| {
                        style.split_axis = Some(axis);
                        style.cursor = Some(match axis {
                            SplitAxis::Horizontal => CursorStyle::EwResize,
                            SplitAxis::Vertical => CursorStyle::NsResize,
                        });
                        style.control_chrome = true;
                        style.double_click_activation = reset.is_some();
                        style.layout.direction = direction;
                        style.shrink = 0.;
                        style.set_dimension("min_width", 0.into());
                        style.set_dimension("min_height", 0.into());
                        style.align = Some(Align::Stretch);
                        style.justify = Some(Justify::Center);
                        if vertical {
                            style.set_dimension("height", grip.into());
                            style.set_edge("margin", "top", (-overlap).into());
                            style.set_edge("margin", "bottom", (-overlap).into());
                        } else {
                            style.set_dimension("width", grip.into());
                            style.set_edge("margin", "left", (-overlap).into());
                            style.set_edge("margin", "right", (-overlap).into());
                        }
                        style
                    },
                    |cx, _| {
                        reset_requested = reset.is_some() && cx.engine.clicked(cx.parent);
                        let active = cx.pressed() || cx.hovered();
                        if active || gap.is_none() {
                            let line = column(cx).shrink(0.);
                            let line = if vertical {
                                line.height(1.)
                            } else {
                                line.width(1.)
                            };
                            line.background(if active { Color::Accent } else { Color::Border })
                                .end();
                        }
                    },
                );
                pane(cx, axis, lengths[1], bounds[1], !sized_second).children(second);

                if reset_requested {
                    *value = geometry.reset(reset.expect("configured reset"));
                } else if divider.input()
                    && let Some(chosen) = geometry.binding(position as f32)
                {
                    *value = chosen;
                }
                if value.to_bits() != before {
                    cx.request_rebuild();
                }
            });
        value.to_bits() != before
    }
}

fn nonnegative(value: f32) -> f32 {
    if value.is_finite() { value.max(0.) } else { 0. }
}

fn pane_lengths(
    room: f32,
    requested: f32,
    sized_second: bool,
    bounds: [PaneBounds; 2],
) -> [f32; 2] {
    let index = usize::from(sized_second);
    let [sized, rest] = [bounds[index], bounds[1 - index]];
    let lower = sized.min.max(room - rest.max).min(sized.max);
    let upper = (room - rest.min).min(sized.max).max(sized.min);
    let fixed = requested.clamp(lower.min(upper), upper);
    let remainder = (room - fixed).clamp(rest.min, rest.max);
    if sized_second {
        [remainder, fixed]
    } else {
        [fixed, remainder]
    }
}

fn pane<'u, 'e>(
    cx: &'u mut UiContext<'e>,
    axis: SplitAxis,
    length: f32,
    bounds: PaneBounds,
    flexible: bool,
) -> Layout<'u, 'e> {
    let pane = column(cx)
        .clip(true)
        .min_width(0.)
        .min_height(0.)
        .grow(if flexible { 1. } else { 0. })
        .shrink(if flexible { 1. } else { 0. });
    if axis.vertical() {
        let pane = pane.min_height(bounds.min);
        let pane = if bounds.max.is_finite() {
            pane.max_height(bounds.max)
        } else {
            pane
        };
        if flexible { pane } else { pane.height(length) }
    } else {
        let pane = pane.min_width(bounds.min);
        let pane = if bounds.max.is_finite() {
            pane.max_width(bounds.max)
        } else {
            pane
        };
        if flexible { pane } else { pane.width(length) }
    }
}

/// Split side by side, with a logical-pixel leading pane size.
#[track_caller]
pub fn split(
    cx: &mut UiContext,
    size: &mut f32,
    first: impl FnOnce(&mut UiContext),
    second: impl FnOnce(&mut UiContext),
) -> bool {
    split_pane(cx, size).panes(first, second)
}

/// Split with the first pane above the second.
#[track_caller]
pub fn split_vertical(
    cx: &mut UiContext,
    size: &mut f32,
    first: impl FnOnce(&mut UiContext),
    second: impl FnOnce(&mut UiContext),
) -> bool {
    split_pane(cx, size).vertical().panes(first, second)
}

/// Split side by side, with a proportional leading pane size.
#[track_caller]
pub fn split_percent(
    cx: &mut UiContext,
    percent: &mut f32,
    first: impl FnOnce(&mut UiContext),
    second: impl FnOnce(&mut UiContext),
) -> bool {
    split_pane(cx, percent).percent().panes(first, second)
}

/// Split vertically, with a proportional top pane size.
#[track_caller]
pub fn split_vertical_percent(
    cx: &mut UiContext,
    percent: &mut f32,
    first: impl FnOnce(&mut UiContext),
    second: impl FnOnce(&mut UiContext),
) -> bool {
    split_pane(cx, percent)
        .vertical()
        .percent()
        .panes(first, second)
}
