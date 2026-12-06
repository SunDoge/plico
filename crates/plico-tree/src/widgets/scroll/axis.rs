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
