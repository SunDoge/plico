use kurbo::{Rect, Vec2};

use crate::{FlexDirection, Point, Size};

/// Main axis for viewports, dividers and tracks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Axis {
    #[default]
    Vertical,
    Horizontal,
}

impl Axis {
    pub(super) fn other(self) -> Self {
        match self {
            Self::Vertical => Self::Horizontal,
            Self::Horizontal => Self::Vertical,
        }
    }

    pub(super) fn from_vertical(vertical: bool) -> Self {
        if vertical {
            Self::Vertical
        } else {
            Self::Horizontal
        }
    }

    /// Map (x, y) to (cross, along), or back. Logical reversal (RTL, bottom
    /// to top) is a separate decision made by the control.
    pub(super) fn orient<T>(self, x: T, y: T) -> (T, T) {
        match self {
            Self::Vertical => (x, y),
            Self::Horizontal => (y, x),
        }
    }

    pub(super) fn size(self, size: Size) -> Size {
        let (width, height) = self.orient(size.width, size.height);
        Size::new(width, height)
    }

    pub(super) fn rect(self, rect: Rect) -> Rect {
        let (x0, y0) = self.orient(rect.x0, rect.y0);
        let (x1, y1) = self.orient(rect.x1, rect.y1);
        Rect::new(x0, y0, x1, y1)
    }

    pub(super) fn point(self, cross: f32, along: f32) -> Point {
        let (x, y) = self.orient(cross, along);
        Point::new(x, y)
    }

    pub(super) fn shift(self, distance: f64) -> Vec2 {
        let (x, y) = self.orient(0., distance);
        Vec2::new(x, y)
    }

    pub(super) fn direction(self) -> FlexDirection {
        match self {
            Self::Vertical => FlexDirection::Column,
            Self::Horizontal => FlexDirection::Row,
        }
    }
}

impl From<Axis> for crate::GestureAxis {
    fn from(axis: Axis) -> Self {
        match axis {
            Axis::Vertical => Self::Vertical,
            Axis::Horizontal => Self::Horizontal,
        }
    }
}
