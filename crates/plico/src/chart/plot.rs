// Translated from MyGO ui/chart/chart.go. See third_party/README.md.

use crate::{
    Align, Display, GridLine, InnerResponse, Justify, Layout, Length, Position, Track, UiContext,
    percent,
    widgets::{column, grid, row, text},
};

use super::{Span, Tick};

/// Where an axis sits relative to the drawing area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// Axes are optional. Labels participate in the plot's layout.
#[derive(Clone, Copy, Debug, Default)]
pub struct Axes<'a> {
    pub left: &'a [Tick],
    pub right: &'a [Tick],
    pub top: &'a [Tick],
    pub bottom: &'a [Tick],
}

/// A grid of axes around a styleable drawing area.
pub struct Plot<'u, 'e, 'a> {
    layout: Layout<'u, 'e>,
    axes: Axes<'a>,
}

impl crate::ImplicitKey for Plot<'_, '_, '_> {
    fn key_of(&self) -> crate::Key {
        self.layout.key_of()
    }

    fn set_key(mut self, key: crate::Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

/// Declare a plot. Give it a height or configure it to fill its parent.
pub fn plot<'u, 'e, 'a>(cx: &'u mut UiContext<'e>, axes: Axes<'a>) -> Plot<'u, 'e, 'a> {
    Plot {
        layout: grid(cx),
        axes,
    }
}

impl<'u, 'e> Plot<'u, 'e, '_> {
    /// Configure the plot's outer grid using ordinary layout properties.
    pub fn configure(mut self, configure: impl FnOnce(Layout<'u, 'e>) -> Layout<'u, 'e>) -> Self {
        self.layout = configure(self.layout);
        self
    }

    pub fn height(self, height: impl Into<Length>) -> Self {
        self.configure(|layout| layout.height(height))
    }

    pub fn gap(self, gap: impl Into<Length>) -> Self {
        self.configure(|layout| layout.gap(gap))
    }

    pub fn aria_label(self, label: &str) -> Self {
        self.configure(|layout| layout.aria_label(label))
    }

    /// Style the middle cell and declare marks as its children.
    pub fn area<R>(
        self,
        build: impl FnOnce(Layout<'_, '_>) -> InnerResponse<R>,
    ) -> InnerResponse<R> {
        self.area_with_labels(
            |cx, _, tick| {
                text(cx, &tick.label).no_wrap().shrink(0.);
            },
            build,
        )
    }

    /// Provide custom axis labels. A label sits in a slot with zero size
    /// along its axis, centered on the tick.
    pub fn area_with_labels<R>(
        self,
        mut label: impl FnMut(&mut UiContext<'_>, Side, &Tick),
        build: impl FnOnce(Layout<'_, '_>) -> InnerResponse<R>,
    ) -> InnerResponse<R> {
        let axes = self.axes;
        let column_index = 1 + i16::from(!axes.left.is_empty());
        let row_index = 1 + i16::from(!axes.top.is_empty());
        let tracks = |before: &[Tick], after: &[Tick]| {
            (!before.is_empty())
                .then_some(Track::MaxContent)
                .into_iter()
                .chain(std::iter::once(Track::Fr(1.)))
                .chain((!after.is_empty()).then_some(Track::MaxContent))
        };
        self.layout
            .grid_columns(tracks(axes.left, axes.right))
            .grid_rows(tracks(axes.top, axes.bottom))
            .children(|cx| {
                let area = cell(
                    column(cx)
                        .position(Position::Relative)
                        .min_width(0.)
                        .min_height(0.),
                    column_index,
                    row_index,
                );
                let result = build(area).inner;
                for (side, ticks, col, row) in [
                    (Side::Left, axes.left, 1, row_index),
                    (Side::Right, axes.right, column_index + 1, row_index),
                    (Side::Top, axes.top, column_index, 1),
                    (Side::Bottom, axes.bottom, column_index, row_index + 1),
                ] {
                    if !ticks.is_empty() {
                        cx.keyed(side as u64, |cx| {
                            axis(cx, side, ticks, col, row, &mut label)
                        });
                    }
                }
                result
            })
    }
}

fn cell<'u, 'e>(layout: Layout<'u, 'e>, col: i16, row: i16) -> Layout<'u, 'e> {
    layout
        .grid_column(GridLine::Line(col), GridLine::Auto)
        .grid_row(GridLine::Line(row), GridLine::Auto)
}

#[crate::component]
fn axis(
    cx: &mut UiContext<'_>,
    side: Side,
    ticks: &[Tick],
    col: i16,
    row_index: i16,
    label: &mut impl FnMut(&mut UiContext<'_>, Side, &Tick),
) {
    let vertical = matches!(side, Side::Left | Side::Right);
    let position = |tick: &Tick| if vertical { 1. - tick.at } else { tick.at };
    let mut sorted: Vec<_> = ticks
        .iter()
        .filter(|tick| (-1e-4..=1.0001).contains(&position(tick)))
        .collect();
    sorted.sort_by(|a, b| position(a).total_cmp(&position(b)));
    let layout = if vertical { column(cx) } else { row(cx) };
    cell(layout, col, row_index).children(|cx| {
        let mut previous = 0.;
        for (index, tick) in sorted.into_iter().enumerate() {
            let position = position(tick).clamp(previous, 1.);
            cx.keyed(index as u64, |cx| {
                column(cx).flex_basis(0.).grow(position - previous).end();
                let slot = match side {
                    Side::Left => row(cx)
                        .height(0.)
                        .align(Align::Center)
                        .justify(Justify::End),
                    Side::Right => row(cx).height(0.).align(Align::Center),
                    Side::Top => column(cx)
                        .width(0.)
                        .align(Align::Center)
                        .justify(Justify::End),
                    Side::Bottom => column(cx).width(0.).align(Align::Center),
                };
                slot.shrink(0.).children(|cx| label(cx, side, tick));
            });
            previous = position;
        }
        column(cx).flex_basis(0.).grow(1. - previous).end();
    });
}

fn positioned<'u, 'e>(cx: &'u mut UiContext<'e>, x: f32, y: f32) -> Layout<'u, 'e> {
    let mark = column(cx).absolute(0., 0.);
    if x.is_finite() && y.is_finite() && (x * 100.).is_finite() && (y * 100.).is_finite() {
        mark.inset_left(percent(x * 100.))
            .inset_top(percent((1. - y) * 100.))
    } else {
        mark.display(Display::None)
    }
}

/// Cover the given spans. Either span may be descending.
pub fn rect<'u, 'e>(cx: &'u mut UiContext<'e>, x: Span, y: Span) -> Layout<'u, 'e> {
    let width = (x.hi - x.lo).abs() * 100.;
    let height = (y.hi - y.lo).abs() * 100.;
    let mark = positioned(cx, x.lo.min(x.hi), y.lo.max(y.hi));
    if width.is_finite() && height.is_finite() {
        mark.width_percent(width).height_percent(height)
    } else {
        mark.display(Display::None)
    }
}

/// Center a fixed-size mark at a point in the plot.
pub fn point<'u, 'e>(
    cx: &'u mut UiContext<'e>,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> Layout<'u, 'e> {
    let mark = positioned(cx, x, y);
    if width.is_finite() && width >= 0. && height.is_finite() && height >= 0. {
        mark.width(width)
            .height(height)
            .margin_left(-width * 0.5)
            .margin_top(-height * 0.5)
    } else {
        mark.display(Display::None)
    }
}

/// A vertical rule spanning the plot at a horizontal fraction.
pub fn rule_x<'u, 'e>(cx: &'u mut UiContext<'e>, x: f32, width: f32) -> Layout<'u, 'e> {
    let mark = positioned(cx, x, 1.);
    if width.is_finite() && width >= 0. {
        mark.inset_bottom(0.).width(width).margin_left(-width * 0.5)
    } else {
        mark.display(Display::None)
    }
}

/// A horizontal rule spanning the plot at an upward fraction.
pub fn rule_y<'u, 'e>(cx: &'u mut UiContext<'e>, y: f32, height: f32) -> Layout<'u, 'e> {
    let mark = positioned(cx, 0., y);
    if height.is_finite() && height >= 0. {
        mark.inset_right(0.)
            .height(height)
            .margin_top(-height * 0.5)
    } else {
        mark.display(Display::None)
    }
}

/// Place arbitrary content relative to a point using its natural dimensions.
#[crate::component]
pub fn anchor<R>(
    cx: &mut UiContext<'_>,
    x: f32,
    y: f32,
    horizontal: Align,
    vertical: Align,
    build: impl FnOnce(&mut UiContext<'_>) -> R,
) -> InnerResponse<R> {
    positioned(cx, x, y)
        .width(0.)
        .height(0.)
        .flex_direction(crate::FlexDirection::Row)
        .align(vertical)
        .children(|cx| {
            column(cx)
                .width(0.)
                .align(horizontal)
                .shrink(0.)
                .children(build)
                .inner
        })
}
