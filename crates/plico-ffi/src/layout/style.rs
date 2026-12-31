use crate::error::{Error, Result};
use taffy::prelude::*;

const ABSOLUTE: u32 = 1;
const WRAP: u32 = 2;
const HIDDEN: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Length {
    pub value: f32,
    pub unit: u32,
}

impl Length {
    fn dimension<T: FromLength + FromPercent + TaffyAuto>(self) -> T {
        match self.unit {
            1 => length(self.value),
            2 => percent(self.value),
            _ => auto(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Edges {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Edges {
    fn values(self) -> [f32; 4] {
        [self.left, self.top, self.right, self.bottom]
    }

    fn lengths<T: FromLength>(self) -> Rect<T> {
        Rect {
            left: length(self.left),
            top: length(self.top),
            right: length(self.right),
            bottom: length(self.bottom),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Node {
    pub parent: u32,
    pub flags: u32,
    pub direction: u32,
    pub align: u32,
    pub justify: u32,
    pub align_self: u32,
    pub grid_columns: u32,
    pub column_span: u32,
    pub width: Length,
    pub height: Length,
    pub min_width: Length,
    pub min_height: Length,
    pub max_width: Length,
    pub max_height: Length,
    pub basis: Length,
    pub grow: f32,
    pub shrink: f32,
    pub gap_x: f32,
    pub gap_y: f32,
    pub x: f32,
    pub y: f32,
    pub padding: Edges,
    pub margin: Edges,
    pub measure_revision: u64,
}

fn alignment(tag: u32) -> AlignItems {
    match tag {
        1 => AlignItems::START,
        2 => AlignItems::CENTER,
        3 => AlignItems::END,
        4 => AlignItems::STRETCH,
        5 => AlignItems::BASELINE,
        _ => AlignItems::NORMAL,
    }
}

impl Node {
    pub fn validate(&self, index: usize) -> Result<()> {
        let invalid = |reason| Error::Invalid {
            kind: "layout node",
            index,
            reason,
        };
        if self.direction > 3
            || self.align > 5
            || self.align_self > 5
            || self.justify > 6
            || self.flags & !(ABSOLUTE | WRAP | HIDDEN) != 0
            || self.grid_columns > 1024
            || self.column_span > 1024
        {
            return Err(invalid("invalid style tag, flag or grid track count"));
        }
        let dimensions = [
            self.width,
            self.height,
            self.min_width,
            self.min_height,
            self.max_width,
            self.max_height,
            self.basis,
        ];
        if dimensions
            .iter()
            .any(|d| d.unit > 2 || !d.value.is_finite() || d.value < 0.)
        {
            return Err(invalid("invalid length"));
        }
        if !self.x.is_finite()
            || !self.y.is_finite()
            || !self.margin.values().into_iter().all(f32::is_finite)
            || self
                .padding
                .values()
                .into_iter()
                .chain([self.grow, self.shrink, self.gap_x, self.gap_y])
                .any(|v| !v.is_finite() || v < 0.)
        {
            return Err(invalid("invalid spacing or flex factor"));
        }
        Ok(())
    }

    pub fn style(&self) -> Style {
        let mut s = Style {
            size: Size {
                width: self.width.dimension(),
                height: self.height.dimension(),
            },
            min_size: Size {
                width: self.min_width.dimension(),
                height: self.min_height.dimension(),
            },
            max_size: Size {
                width: self.max_width.dimension(),
                height: self.max_height.dimension(),
            },
            flex_direction: match self.direction {
                1 => FlexDirection::Column,
                2 => FlexDirection::RowReverse,
                3 => FlexDirection::ColumnReverse,
                _ => FlexDirection::Row,
            },
            flex_wrap: if self.flags & WRAP != 0 {
                FlexWrap::Wrap
            } else {
                FlexWrap::NoWrap
            },
            flex_basis: self.basis.dimension(),
            flex_grow: self.grow,
            flex_shrink: self.shrink,
            gap: Size {
                width: length(self.gap_x),
                height: length(self.gap_y),
            },
            padding: self.padding.lengths(),
            margin: self.margin.lengths(),
            align_items: alignment(self.align),
            align_self: (self.align_self != 0).then(|| alignment(self.align_self)),
            justify_content: match self.justify {
                1 => JustifyContent::START,
                2 => JustifyContent::CENTER,
                3 => JustifyContent::END,
                4 => JustifyContent::SPACE_BETWEEN,
                5 => JustifyContent::SPACE_AROUND,
                6 => JustifyContent::SPACE_EVENLY,
                _ => JustifyContent::NORMAL,
            },
            ..Style::default()
        };
        if self.flags & ABSOLUTE != 0 {
            s.position = Position::Absolute;
            s.inset.left = length(self.x);
            s.inset.top = length(self.y);
        }
        if self.grid_columns != 0 {
            s.display = Display::Grid;
            s.grid_template_columns = evenly_sized_tracks(self.grid_columns as u16);
        }
        if self.column_span != 0 {
            s.grid_column = span(self.column_span as u16);
        }
        if self.flags & HIDDEN != 0 {
            s.display = Display::None;
        }
        s
    }
}
