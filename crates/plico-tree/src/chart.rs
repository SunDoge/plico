//! Retained axes and marks following MyGO's ui/chart (MIT; licenses/MyGo-MIT.txt).
//! Normalized fractions increase to the right and upward.

mod axis;
mod inspect;
use axis::axis;
pub use inspect::{Inspection, inspect};

pub use plico::chart::{Axes, Side};

use crate::{
    Align, Color, Justify, Length, Ui,
    widgets::{Flex, Grid, column, grid},
};
use plico::{
    Track, TrackSize,
    chart::{Span, Tick},
    drawing::{BezPath, Drawing, Rect},
};

/// Owned chart grid with optional axes around its drawing area.
#[must_use = "call .show(ui, ...) to declare the plot"]
pub struct Plot<'a> {
    axes: Axes<'a>,
    grid: Grid,
}

pub fn plot(axes: Axes<'_>) -> Plot<'_> {
    Plot {
        axes,
        grid: grid().width_full().height(200.).gap(8.),
    }
}

impl Plot<'_> {
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.grid = self.grid.height(height);
        self
    }

    pub fn padding_x(mut self, padding: f32) -> Self {
        self.grid = self.grid.padding_x(padding);
        self
    }

    /// The callback can style the middle cell and declare its marks.
    #[track_caller]
    pub fn show<R>(self, ui: &mut Ui<'_>, build: impl FnOnce(&mut Ui<'_>, Flex) -> R) -> R {
        let axes = self.axes;
        let x = 1 + i16::from(!axes.left.is_empty());
        let y = 1 + i16::from(!axes.top.is_empty());
        self.grid
            .grid_columns(tracks(axes.left, axes.right))
            .grid_rows(tracks(axes.top, axes.bottom))
            .show(ui, |ui| {
                let area = column().grid_cell(x, y).min_width(0.).min_height(0.);
                let result = build(ui, area);
                for (side, ticks, col, row) in [
                    (Side::Left, axes.left, 1, y),
                    (Side::Right, axes.right, x + 1, y),
                    (Side::Top, axes.top, x, 1),
                    (Side::Bottom, axes.bottom, x, y + 1),
                ] {
                    if !ticks.is_empty() {
                        ui.keyed(side as u8, |ui| axis(ui, side, ticks, col, row));
                    }
                }
                result
            })
            .inner
    }
}

fn tracks(before: &[Tick], after: &[Tick]) -> impl Iterator<Item = Track> + use<> {
    (!before.is_empty())
        .then_some(Track::MaxContent)
        .into_iter()
        .chain([Track::MinMax(TrackSize::Px(0.), TrackSize::Fr(1.))])
        .chain((!after.is_empty()).then_some(Track::MaxContent))
}

fn at(x: f32, y: f32) -> Option<Flex> {
    let x = x * 100.;
    let y = (1. - y) * 100.;
    (x.is_finite() && y.is_finite())
        .then(|| column().absolute(Length::Percent(x), Length::Percent(y)))
}

/// A fixed-size mark centered on a normalized observation.
pub fn point(x: f32, y: f32, width: f32, height: f32) -> Option<Flex> {
    if !width.is_finite() || !height.is_finite() || width < 0. || height < 0. {
        return None;
    }
    Some(
        at(x, y)?
            .width(width)
            .height(height)
            .margin_left(-width * 0.5)
            .margin_top(-height * 0.5),
    )
}

/// A rectangular mark covering the two normalized spans.
pub fn rect(x: Span, y: Span) -> Option<Flex> {
    let width = (x.hi - x.lo).abs() * 100.;
    let height = (y.hi - y.lo).abs() * 100.;
    if !width.is_finite() || !height.is_finite() {
        return None;
    }
    Some(
        at(x.lo.min(x.hi), y.lo.max(y.hi))?
            .width_percent(width)
            .height_percent(height),
    )
}

/// An empty slot for centering an annotation at a normalized point.
pub fn anchor(x: f32, y: f32) -> Option<Flex> {
    Some(
        at(x, y)?
            .width(0.)
            .height(0.)
            .align(Align::Center)
            .justify(Justify::End),
    )
}

/// Draw axis-aligned rules in the plot's current logical bounds.
pub fn grid_lines(drawing: &mut Drawing, bounds: Rect, xs: &[Tick], ys: &[Tick], color: Color) {
    let mut path = BezPath::new();
    for tick in xs {
        let x = plico::chart::x(bounds, tick.at);
        path.move_to((x, bounds.y0));
        path.line_to((x, bounds.y1));
    }
    for tick in ys {
        let y = plico::chart::y(bounds, tick.at);
        path.move_to((bounds.x0, y));
        path.line_to((bounds.x1, y));
    }
    drawing.stroke(path, color, 1.);
}
