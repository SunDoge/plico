//! Renderer-independent layout values. Percentages use 0–100 units.
use serde::{Deserialize, Serialize};
/// Physical or reading-direction-relative point on an attached box.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttachmentPoint {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
    TopStart,
    Start,
    BottomStart,
    TopEnd,
    End,
    BottomEnd,
}

impl AttachmentPoint {
    /// Resolve the point as fractions of the box from its physical top-left.
    pub fn fractions(self, direction: crate::Direction) -> [f32; 2] {
        let (start, end) = if direction == crate::Direction::Rtl {
            (1., 0.)
        } else {
            (0., 1.)
        };
        use AttachmentPoint::*;
        match self {
            TopLeft => [0., 0.],
            Top => [0.5, 0.],
            TopRight => [1., 0.],
            Left => [0., 0.5],
            Center => [0.5, 0.5],
            Right => [1., 0.5],
            BottomLeft => [0., 1.],
            Bottom => [0.5, 1.],
            BottomRight => [1., 1.],
            TopStart => [start, 0.],
            Start => [start, 0.5],
            BottomStart => [start, 1.],
            TopEnd => [end, 0.],
            End => [end, 0.5],
            BottomEnd => [end, 1.],
        }
    }
}

/// A logical length, a percentage, or an automatically resolved size.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Length {
    #[default]
    Auto,
    Px(f32),
    Percent(f32),
}
pub const AUTO: Length = Length::Auto;
pub const fn px(value: f32) -> Length {
    Length::Px(value)
}
pub const fn percent(value: f32) -> Length {
    Length::Percent(value)
}
macro_rules! numeric {($($t:ty),*)=>{$(impl From<$t> for Length {fn from(value:$t)->Self{Self::Px(value as f32)}})*}}
numeric!(f32, f64, u16, u32, usize, i32);
impl Length {
    pub fn valid(self, auto: bool, negative: bool) -> bool {
        match self {
            Self::Auto => auto,
            Self::Px(v) | Self::Percent(v) => v.is_finite() && (negative || v >= 0.),
        }
    }
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Edges<T> {
    pub top: T,
    pub right: T,
    pub bottom: T,
    pub left: T,
}
impl<T: Copy> Edges<T> {
    pub const fn all(value: T) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }
    pub const fn new(top: T, right: T, bottom: T, left: T) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }
    /// Resolve block-start, inline-end, block-end and inline-start to physical edges.
    pub const fn logical(direction: Direction, top: T, end: T, bottom: T, start: T) -> Self {
        match direction {
            Direction::Ltr => Self::new(top, end, bottom, start),
            Direction::Rtl => Self::new(top, start, bottom, end),
        }
    }
    pub fn values(self) -> [T; 4] {
        [self.top, self.right, self.bottom, self.left]
    }
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Display {
    #[default]
    Flex,
    Grid,
    Block,
    None,
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlexDirection {
    #[default]
    Row,
    RowReverse,
    Column,
    ColumnReverse,
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlexWrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
    Balance,
    BalanceReverse,
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoxSizing {
    #[default]
    BorderBox,
    ContentBox,
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    #[default]
    Ltr,
    Rtl,
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Position {
    #[default]
    Static,
    Relative,
    Absolute,
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GridFlow {
    #[default]
    Row,
    Column,
    RowDense,
    ColumnDense,
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum TrackSize {
    Auto,
    MinContent,
    MaxContent,
    Px(f32),
    Percent(f32),
    Fr(f32),
}
impl TrackSize {
    fn valid(self, min: bool) -> bool {
        match self {
            Self::Auto | Self::MinContent | Self::MaxContent => true,
            Self::Px(v) | Self::Percent(v) => v.is_finite() && v >= 0.,
            Self::Fr(v) => !min && v.is_finite() && v >= 0.,
        }
    }
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Track {
    Auto,
    MinContent,
    MaxContent,
    Px(f32),
    Percent(f32),
    Fr(f32),
    MinMax(TrackSize, TrackSize),
    FitContent(Length),
}
pub const fn fr(value: f32) -> Track {
    Track::Fr(value)
}
pub const fn minmax(min: TrackSize, max: TrackSize) -> Track {
    Track::MinMax(min, max)
}
impl From<Length> for Track {
    fn from(v: Length) -> Self {
        match v {
            Length::Auto => Self::Auto,
            Length::Px(v) => Self::Px(v),
            Length::Percent(v) => Self::Percent(v),
        }
    }
}
impl From<&Track> for Track {
    fn from(v: &Track) -> Self {
        *v
    }
}
impl Track {
    pub fn valid(self) -> bool {
        match self {
            Self::Auto | Self::MinContent | Self::MaxContent => true,
            Self::Px(v) | Self::Percent(v) | Self::Fr(v) => v.is_finite() && v >= 0.,
            Self::MinMax(a, b) => a.valid(true) && b.valid(false),
            Self::FitContent(v) => v.valid(false, false),
        }
    }
}
/// Variable-size grid data is retained separately from the Copy Style value.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GridTemplate {
    pub columns: Vec<Track>,
    pub rows: Vec<Track>,
    pub auto_columns: Vec<Track>,
    pub auto_rows: Vec<Track>,
    /// Space-separated cell names, `.` means an unnamed cell. Areas must be rectangular.
    pub areas: Vec<String>,
    /// Named area occupied by this item, resolved by the parent grid.
    pub area: Option<String>,
}
impl GridTemplate {
    /// Maximum number of explicit and automatic track definitions in one grid.
    pub const MAX_TRACKS: usize = 1024;

    pub fn valid(&self) -> bool {
        if self.columns.len() + self.rows.len() + self.auto_columns.len() + self.auto_rows.len()
            > Self::MAX_TRACKS
            || !self
                .columns
                .iter()
                .chain(&self.rows)
                .chain(&self.auto_columns)
                .chain(&self.auto_rows)
                .all(|t| t.valid())
        {
            return false;
        }
        if self.areas.len() > 256 {
            return false;
        }
        let rows: Vec<Vec<_>> = self
            .areas
            .iter()
            .map(|r| r.split_whitespace().collect())
            .collect();
        let width = rows.first().map_or(0, Vec::len);
        if width > 256 || rows.iter().any(|r| r.len() != width || r.is_empty()) {
            return false;
        }
        let mut bounds = std::collections::HashMap::new();
        for (y, row) in rows.iter().enumerate() {
            for (x, name) in row.iter().enumerate() {
                if *name != "." {
                    if !valid_name(name) {
                        return false;
                    }
                    let b = bounds.entry(*name).or_insert((x, y, x, y, 0));
                    b.0 = b.0.min(x);
                    b.1 = b.1.min(y);
                    b.2 = b.2.max(x);
                    b.3 = b.3.max(y);
                    b.4 += 1;
                }
            }
        }
        bounds
            .values()
            .all(|&(x0, y0, x1, y1, n)| n == (x1 - x0 + 1) * (y1 - y0 + 1))
            && self.area.as_ref().is_none_or(|a| valid_name(a))
    }
}
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}
