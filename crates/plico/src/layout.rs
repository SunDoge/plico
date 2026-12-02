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

/// Which sticky distances use the corresponding scrollport dimension as a percentage basis.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StickyPercent {
    pub top: bool,
    pub bottom: bool,
    pub inline_start: bool,
    pub inline_end: bool,
}

impl StickyPercent {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GridLine {
    #[default]
    Auto,
    Line(i16),
    Span(u16),
}
impl GridLine {
    pub fn valid(self) -> bool {
        match self {
            Self::Auto => true,
            Self::Line(n) => n != 0,
            Self::Span(n) => n > 0,
        }
    }
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutStyle {
    /// Segment geometry for rounded outer corners and an overlaid focus outline.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joined_edge: Option<crate::JoinedEdge>,
    pub display: Display,
    pub min_size: [Option<Length>; 2],
    pub max_size: [Option<Length>; 2],
    pub margin: Option<Edges<Length>>,
    pub padding: Option<Edges<Length>>,
    pub inset: Option<Edges<Length>>,
    pub gap: [Option<Length>; 2],
    pub flex_direction: Option<FlexDirection>,
    pub flex_wrap: Option<FlexWrap>,
    pub flex_basis: Length,
    pub flex_line_count: u16,
    pub align_self: Option<crate::Align>,
    pub justify_self: Option<crate::Align>,
    pub justify_items: Option<crate::Align>,
    pub align_content: Option<crate::Justify>,
    pub aspect_ratio: Option<f32>,
    pub box_sizing: BoxSizing,
    pub direction: Direction,
    pub position: Position,
    pub grid_flow: GridFlow,
    pub grid_row: [GridLine; 2],
    pub grid_column: [GridLine; 2],
    pub template_revision: u64,
    /// Opt in to aligning scroll offsets with descendant snap points.
    #[serde(default, skip_serializing_if = "crate::Snap::is_none")]
    pub scroll_snap: crate::Snap,
    /// Programmatic focus boundary skipped by sequential tab traversal.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub focus_target: bool,
    /// Horizontal and vertical alignment in the nearest scrollport.
    #[serde(default)]
    pub snap_alignment: [Option<crate::Align>; 2],
    /// Honor explicit flex shrink on a composite control.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shrink_control: bool,
    /// Map a bare slider to its padded content box, with no theme thumb inset.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub slider_content_box: bool,
    /// Dismiss on an outside press while preserving input to the underlying surface.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub popup_pass_through: bool,
    /// Opt in to logical start placement and a custom attachment gap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub popup_gap: Option<f32>,
    /// Target and panel points for explicitly attached popups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub popup_attachment: Option<[AttachmentPoint; 2]>,
    /// Distance from the viewport edge for attached panels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub popup_edge_margin: Option<f32>,
    /// Use the panel's resolved attachment point as its transform origin.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub popup_attached_origin: bool,
    /// Attach a popup to the anchor's logical trailing edge.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub popup_after_anchor: bool,
    /// A drawn menu's trigger activates on primary press.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub menu_on_press: bool,
    /// Treat a row of menu commands as one stop in vertical keyboard navigation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drawn_menu_group: bool,
    /// Receive context-menu input on this element and its descendants.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drawn_context_target: bool,
    /// Use menu input policy even when the anchor is a structural element.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drawn_context_panel: bool,
    /// An attachment point relative to the context-menu target's box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub popup_point: Option<[f32; 2]>,
    /// Intrinsic text editor height, optionally bounded by wrapped line count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_line_limits: Option<InputLineLimits>,
    /// Fixed editor line height in logical pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_line_height: Option<f32>,
    /// Paint-only editor caret width; zero hides it without affecting IME bounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_caret_width: Option<f32>,
    /// Paint-only override for an empty editor's placeholder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_placeholder_color: Option<crate::Color>,
    /// Limit user edits to this many UTF-16 code units. Zero is unlimited.
    #[serde(default, skip_serializing_if = "crate::layout::is_zero_usize")]
    pub input_max_length: usize,
    /// Layout node used to present a tree item next to its child group.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tree_item_wrapper: bool,
    /// Descendants handle directional focus separately from enclosing focus groups.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub focus_group_boundary: bool,
    /// Child group of a composed tree item.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tree_child_group: bool,
    /// Tree row carrying an application-owned expanded binding.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tree_managed_disclosure: bool,
    /// Pointer-only child control for managing its enclosing tree row.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tree_disclosure_button: bool,
    /// Continuous decoration on the shaped paragraph.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub text_underline: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub current_page: bool,
}
/// Retained layout inputs for editors that opt in to intrinsic height.
#[doc(hidden)]
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputLineLimits {
    pub minimum: u16,
    /// Zero measures hard paragraphs without wrapping.
    pub maximum: u16,
    pub content_revision: u64,
    pub no_wrap: bool,
}

impl InputLineLimits {
    pub(crate) const fn new(minimum: u16, maximum: u16) -> Self {
        Self {
            minimum,
            maximum,
            content_revision: 0,
            no_wrap: false,
        }
    }
}

impl LayoutStyle {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn valid(self) -> bool {
        self.input_caret_width
            .is_none_or(|width| width.is_finite() && width >= 0.)
            && self
                .input_line_height
                .is_none_or(|height| height.is_finite() && height > 0.)
            && self
                .popup_point
                .is_none_or(|point| point.into_iter().all(f32::is_finite))
            && self
                .popup_gap
                .is_none_or(|gap| gap.is_finite() && gap >= 0.)
            && self
                .popup_edge_margin
                .is_none_or(|margin| margin.is_finite() && margin >= 0.)
            && self
                .min_size
                .into_iter()
                .chain(self.max_size)
                .flatten()
                .all(|v| v.valid(true, false))
            && self
                .margin
                .is_none_or(|e| e.values().into_iter().all(|v| v.valid(true, true)))
            && self
                .padding
                .is_none_or(|e| e.values().into_iter().all(|v| v.valid(false, false)))
            && self
                .inset
                .is_none_or(|e| e.values().into_iter().all(|v| v.valid(true, true)))
            && self
                .gap
                .into_iter()
                .flatten()
                .all(|v| v.valid(false, false))
            && self.flex_basis.valid(true, false)
            && self.aspect_ratio.is_none_or(|v| v.is_finite() && v > 0.)
            && self
                .grid_row
                .into_iter()
                .chain(self.grid_column)
                .all(GridLine::valid)
            && self.snap_alignment.iter().all(|align| {
                matches!(
                    align,
                    None | Some(crate::Align::Start | crate::Align::Center | crate::Align::End)
                )
            })
    }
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
impl crate::Style {
    pub(crate) fn set_dimension(&mut self, name: &str, value: Length) {
        let slot = match name {
            "width" => &mut self.width,
            "height" => &mut self.height,
            "min_width" => &mut self.min_width,
            "min_height" => &mut self.min_height,
            "max_width" => &mut self.max_width,
            "max_height" => &mut self.max_height,
            _ => unreachable!(),
        };
        *slot = if let Length::Px(v) = value {
            Some(v)
        } else {
            None
        };
        match name {
            "width" => {
                self.width_percent = if let Length::Percent(v) = value {
                    Some(v)
                } else {
                    None
                }
            }
            "height" => {
                self.height_percent = if let Length::Percent(v) = value {
                    Some(v)
                } else {
                    None
                }
            }
            _ => {
                let axis = usize::from(name.ends_with("height"));
                let slots = if name.starts_with("min") {
                    &mut self.layout.min_size
                } else {
                    &mut self.layout.max_size
                };
                slots[axis] = if matches!(value, Length::Px(_)) {
                    None
                } else {
                    Some(value)
                };
            }
        }
    }
    pub(crate) fn resolved_edges(self, name: &str) -> Edges<Length> {
        match name {
            "margin" => self.layout.margin.unwrap_or(Edges::all(px(0.))),
            "padding" => self.layout.padding.unwrap_or(Edges::new(
                px(self.vertical_padding()),
                px(self.horizontal_padding()),
                px(self.vertical_padding()),
                px(self.horizontal_padding()),
            )),
            "inset" => self.layout.inset.unwrap_or_else(|| {
                self.absolute.map_or(Edges::all(AUTO), |[x, y]| {
                    Edges::new(px(y), AUTO, AUTO, px(x))
                })
            }),
            _ => unreachable!(),
        }
    }
    pub(crate) fn set_edges(&mut self, name: &str, value: Edges<Length>) {
        match name {
            "margin" => self.layout.margin = Some(value),
            "padding" => self.layout.padding = Some(value),
            "inset" => self.layout.inset = Some(value),
            _ => unreachable!(),
        }
    }
    pub(crate) fn set_edge(&mut self, name: &str, side: &str, value: Length) {
        let mut edges = self.resolved_edges(name);
        match side {
            "top" => edges.top = value,
            "right" => edges.right = value,
            "bottom" => edges.bottom = value,
            "left" => edges.left = value,
            _ => unreachable!(),
        }
        self.set_edges(name, edges);
    }
    pub(crate) fn set_spacing(&mut self, name: &str, value: Length) {
        if name == "gap" {
            self.gap = if let Length::Px(v) = value { v } else { 0. };
            self.layout.gap = if matches!(value, Length::Px(_)) {
                [None, None]
            } else {
                [Some(value); 2]
            };
            return;
        }
        if name == "padding" {
            self.padding = if let Length::Px(v) = value { v } else { 0. };
            self.padding_x = None;
            self.padding_y = None;
            self.layout.padding = if matches!(value, Length::Px(_)) {
                None
            } else {
                Some(Edges::all(value))
            };
            return;
        }
        if self.layout.padding.is_none()
            && let Length::Px(v) = value
        {
            if name == "padding_x" {
                self.padding_x = Some(v);
            } else {
                self.padding_y = Some(v);
            }
            return;
        }
        for side in if name == "padding_x" {
            ["left", "right"]
        } else {
            ["top", "bottom"]
        } {
            self.set_edge("padding", side, value);
        }
    }
}

fn is_zero_usize(value: &usize) -> bool {
    *value == 0
}

/// Grid layout feedback in logical pixels, relative to the container's border box.
/// Each pair is a track's physical start and end, in declaration order.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedGridTracks {
    pub columns: Vec<[f32; 2]>,
    pub rows: Vec<[f32; 2]>,
    pub scroll_offset: [f32; 2],
    pub content_box: [f32; 4],
    pub border_box_size: [f32; 2],
}

/// Computed CSS box geometry, in logical pixels. Sides are top, right, bottom, left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedBoxModel {
    pub margin: [f32; 4],
    pub border: [f32; 4],
    pub padding: [f32; 4],
    pub position: [f32; 2],
    pub border_size: [f32; 2],
    pub content_size: [f32; 2],
    /// Current offset and full scrollable extent, for scrolling containers.
    pub scroll: Option<([f32; 2], [f32; 2])>,
}
