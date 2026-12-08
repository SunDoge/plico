use kurbo::{Rect, Vec2};

use crate::{FlexDirection, Point, Size};

/// Direction in which the viewport lays out and scrolls its children.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollAxis {
    #[default]
    Vertical,
    Horizontal,
}

impl ScrollAxis {
    pub(super) fn other(self) -> Self {
        match self {
            Self::Vertical => Self::Horizontal,
            Self::Horizontal => Self::Vertical,
        }
    }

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

impl super::ScrollWidget {
    pub(super) fn horizontal_rtl(&self) -> bool {
        self.axis == ScrollAxis::Horizontal && self.rtl()
    }

    pub(super) fn rtl(&self) -> bool {
        self.style.direction == plico::Direction::Rtl
    }

    pub(super) fn axis_delta(&self, axis: ScrollAxis, delta: f32) -> f32 {
        if axis == ScrollAxis::Horizontal && self.rtl() {
            -delta
        } else {
            delta
        }
    }

    /// Convert a physical-axis displacement to a logical distance from the leading edge.
    pub(crate) fn logical_delta(&self, delta: f32) -> f32 {
        self.axis_delta(self.axis, delta)
    }
}
