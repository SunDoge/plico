use crate::Entity;
fn is_false(value: &bool) -> bool {
    !*value
}
fn default_alpha_one() -> f32 {
    1.
}

/// Attaches a stable call-site identity to a builder for automatic node keys.
///
/// The `#[component]` macro injects `site_id` at builder call sites inside
/// component functions; builders that already carry an explicit
/// [`crate::Key`] keep it. App-defined builders implement this trait so the
/// macro can key them the same way as the built-in widgets.
pub trait ImplicitKey: Sized {
    /// The key this builder currently carries; `Auto` means unassigned.
    ///
    /// Internal protocol backing the [`Self::key`] and [`Self::site_id`]
    /// defaults; applications implement the two accessors only.
    #[doc(hidden)]
    fn key_of(&self) -> Key;
    /// Overwrite the carried key unconditionally.
    #[doc(hidden)]
    fn set_key(self, key: Key) -> Self;

    /// Set an explicit key, overriding any automatic identity.
    #[inline(always)]
    fn key(self, key: impl Into<Key>) -> Self {
        self.set_key(key.into())
    }
    /// Attach `site` as the generated key unless an explicit key is present.
    #[inline(always)]
    fn site_id(self, site: u64) -> Self {
        if matches!(self.key_of(), Key::Auto(_)) {
            self.set_key(Key::Generated(site))
        } else {
            self
        }
    }
}

/// Static labels and numeric business IDs require no per-frame String allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Static(&'static str),
    Number(u64),
    Auto(u32),
    /// Lexical declaration ID emitted by component/view macros.
    Generated(u64),
}
impl From<&'static str> for Key {
    #[inline(always)]
    fn from(key: &'static str) -> Self {
        Self::Static(key)
    }
}
impl From<u64> for Key {
    #[inline(always)]
    fn from(key: u64) -> Self {
        Self::Number(key)
    }
}
impl From<usize> for Key {
    #[inline(always)]
    fn from(key: usize) -> Self {
        Self::Number(key as u64)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Identity {
    pub parent: Entity,
    pub key: Key,
    pub scope: u64,
}
/// The outer edge of a segment that shares its parent's border.
#[doc(hidden)]
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum JoinedEdge {
    Left,
    Right,
    BorderedLeft,
    BorderedRight,
}

impl JoinedEdge {
    pub const fn new(outer_right: bool, bordered: bool) -> Self {
        match (outer_right, bordered) {
            (false, false) => Self::Left,
            (true, false) => Self::Right,
            (false, true) => Self::BorderedLeft,
            (true, true) => Self::BorderedRight,
        }
    }

    pub const fn outer_right(self) -> bool {
        matches!(self, Self::Right | Self::BorderedRight)
    }

    pub const fn border_width(self) -> f32 {
        if matches!(self, Self::BorderedLeft | Self::BorderedRight) {
            1.
        } else {
            0.
        }
    }
}

/// Each variant's interaction and leaf classification lives in its
/// `#[kind(...)]` annotation, so a new kind cannot silently miss either
/// classification. Append kinds at the end
/// to preserve existing discriminant fast paths; the wire representation
/// uses names, not these internal discriminant values.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, plico_macros::KindClass,
)]
pub enum Kind {
    #[kind]
    Root,
    #[kind(interactive)]
    Overlay,
    #[kind]
    Dialog,
    /// Noninteractive group carrying a host-timed tooltip description.
    #[kind]
    TooltipAnchor,
    #[kind]
    Column,
    #[kind]
    Row,
    #[kind(leaf)]
    Text,
    #[kind(interactive, leaf)]
    TextInput,
    #[kind(leaf)]
    Svg,
    #[kind(leaf)]
    Shader,
    /// Decoded raster image carried as hex-encoded asset bytes.
    #[kind(leaf)]
    Image,
    #[kind(interactive, leaf)]
    Slider,
    /// A composed numeric editor whose children provide its visuals.
    #[kind(interactive)]
    ValueControl,
    #[kind(interactive, leaf)]
    Button,
    #[kind(interactive, leaf)]
    ButtonBase,
    #[kind(interactive, leaf)]
    Switch,
    #[kind(interactive, leaf)]
    Checkbox,
    /// Scrollable composite with a single keyboard focus owner.
    #[kind(interactive)]
    Collection,
    /// An activatable collection item; nested controls remain independent.
    #[kind(interactive)]
    CollectionItem,
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Color {
    Literal(u32),
    Foreground,
    Surface,
    Accent,
    OnAccent,
    Muted,
    Panel,
    Control,
    Selection,
    Border,
    ControlHover,
    ControlPressed,
    AccentHover,
    AccentPressed,
    Focus,
    /// A good or complete state, as a meter below its warning level.
    Success,
    /// A level that calls for attention, as a meter at its warning level.
    Warning,
    /// A level that needs action, as a meter at its critical level.
    Danger,
    /// Informational state, independent of the interactive accent.
    Info,
    /// Straight-alpha sRGB literal in CSS `0xRRGGBBAA` order.
    Rgba(u32),
}
impl Color {
    /// Create a straight-alpha sRGB color from 8-bit channels.
    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        let rgba = u32::from_be_bytes([red, green, blue, alpha]);
        if alpha == 255 {
            Self::Literal(rgba >> 8)
        } else {
            Self::Rgba(rgba)
        }
    }
    /// Scale the alpha channel of a literal sRGB or RGBA color by `alpha` in `0..=1`.
    /// For semantic theme tokens, resolve through [`crate::Theme::with_alpha`].
    pub fn with_alpha(self, alpha: f32) -> Self {
        let scale = alpha.clamp(0., 1.);
        match self {
            Self::Literal(rgb) => Self::rgba(
                ((rgb >> 16) & 255) as u8,
                ((rgb >> 8) & 255) as u8,
                (rgb & 255) as u8,
                (scale * 255.).round().clamp(0., 255.) as u8,
            ),
            Self::Rgba(rgba) => {
                let [r, g, b, a] = rgba.to_be_bytes();
                let next = (f32::from(a) * scale).round().clamp(0., 255.) as u8;
                Self::rgba(r, g, b, next)
            }
            other => other,
        }
    }
}
/// Logical corner radii in clockwise order, starting at the top left.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CornerRadii {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}
impl CornerRadii {
    pub const fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }
    pub const fn uniform(radius: f32) -> Self {
        Self::new(radius, radius, radius, radius)
    }
    pub const fn top(radius: f32) -> Self {
        Self::new(radius, radius, 0., 0.)
    }
    pub const fn bottom(radius: f32) -> Self {
        Self::new(0., 0., radius, radius)
    }
    pub const fn left(radius: f32) -> Self {
        Self::new(radius, 0., 0., radius)
    }
    pub const fn right(radius: f32) -> Self {
        Self::new(0., radius, radius, 0.)
    }
    pub fn valid(self) -> bool {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.)
    }
}
/// A two-stop linear gradient background. `angle_deg` follows CSS convention:
/// `0` points up, `90` points right, `180` points down.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LinearGradient {
    pub angle_deg: f32,
    pub start: Color,
    pub end: Color,
}
impl LinearGradient {
    pub const fn new(angle_deg: f32, start: Color, end: Color) -> Self {
        Self {
            angle_deg,
            start,
            end,
        }
    }
    pub fn valid(self) -> bool {
        self.angle_deg.is_finite()
    }
}
/// Initial presentation for a newly mounted group. Geometry is laid out at
/// its target size; the host samples these paint-only channels as one timeline.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Presentation {
    pub opacity: f32,
    pub scale: [f32; 2],
    pub translate: [f32; 2],
}
impl Default for Presentation {
    fn default() -> Self {
        Self {
            opacity: 1.,
            scale: [1., 1.],
            translate: [0., 0.],
        }
    }
}
impl Presentation {
    pub fn valid(self) -> bool {
        self.opacity.is_finite()
            && (0. ..=1.).contains(&self.opacity)
            && self.scale.iter().all(|v| v.is_finite() && *v >= 0.)
            && self.translate.iter().all(|v| v.is_finite())
    }
}
mod bezier;
pub use bezier::CubicBezier;

/// Timing curve an animation maps its progress through, as CSS's do
/// (MyGO's Easing). `sample` is exact and `slope` its derivative, for
/// handing momentum on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Easing {
    /// Constant velocity.
    Linear,
    /// Cubic acceleration.
    EaseIn,
    /// Cubic deceleration.
    #[default]
    EaseOut,
    /// Symmetric cubic acceleration and deceleration.
    EaseInOut,
    CubicBezier(CubicBezier),
    /// Traverse the given curve forwards and backwards in one duration.
    Bounce(&'static Easing),
}
impl Easing {
    /// Construct a CSS cubic Bézier curve with validated control points.
    pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self::CubicBezier(CubicBezier::try_from([x1, y1, x2, y2]).expect("invalid timing curve"))
    }
    /// Map loop progress in 0..=1 through the curve.
    pub fn sample(self, progress: f64) -> f64 {
        let progress = progress.clamp(0., 1.);
        match self {
            Self::Bounce(curve) => curve.sample(1. - (2. * progress - 1.).abs()),
            Self::CubicBezier(curve) => curve.sample(progress),
            Self::Linear => progress,
            Self::EaseIn => progress.powi(3),
            Self::EaseOut => 1. - (1. - progress).powi(3),
            Self::EaseInOut if progress < 0.5 => 4. * progress.powi(3),
            Self::EaseInOut => 1. - (-2. * progress + 2.).powi(3) / 2.,
        }
    }
    /// Exact derivative of [`Self::sample`], used to preserve visible velocity
    /// when an easing curve hands off to a spring.
    pub fn slope(self, progress: f64) -> f64 {
        let progress = progress.clamp(0., 1.);
        match self {
            Self::Bounce(curve) if progress < 0.5 => 2. * curve.slope(2. * progress),
            Self::Bounce(curve) => -2. * curve.slope(2. - 2. * progress),
            Self::CubicBezier(curve) => curve.slope(progress),
            Self::Linear => 1.,
            Self::EaseIn => 3. * progress.powi(2),
            Self::EaseOut => 3. * (1. - progress).powi(2),
            Self::EaseInOut if progress < 0.5 => 12. * progress.powi(2),
            Self::EaseInOut => 12. * (1. - progress).powi(2),
        }
    }
}

/// Shared timing presets for interaction feedback and property transitions.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    None,
    Quick,
    #[default]
    Smooth,
    Emphasized,
}
impl Motion {
    pub const fn duration_ms(self) -> u16 {
        match self {
            Self::None => 0,
            Self::Quick => 140,
            Self::Smooth => 240,
            Self::Emphasized => 360,
        }
    }
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
    Baseline,
}

/// How a scrollport comes to rest at its descendants' marked positions.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Snap {
    #[default]
    None,
    Mandatory,
    Proximity,
}

impl Snap {
    pub(crate) fn is_none(&self) -> bool {
        *self == Self::None
    }
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Justify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Stretch,
}
/// Keyboard traversal axis for a composed group whose accessibility role does
/// not itself imply arrow-key navigation (for example an accordion).
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FocusAxis {
    Horizontal,
    Vertical,
    /// Two joined actions that share one Tab stop.
    HorizontalRoving,
    /// One Tab stop with arrow traversal on both axes.
    BothRoving,
    /// One Tab stop with wrapping horizontal navigation.
    HorizontalWrapRoving,
}

impl FocusAxis {
    pub const fn is_roving(self) -> bool {
        matches!(
            self,
            Self::HorizontalRoving | Self::BothRoving | Self::HorizontalWrapRoving
        )
    }

    pub const fn wraps(self) -> bool {
        matches!(self, Self::BothRoving | Self::HorizontalWrapRoving)
    }
}
/// Specialized semantics for composed popup controls, independent of a backend.
/// Portable generic font choice; Default uses the configured window family.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FontFamily {
    #[default]
    Default,
    SansSerif,
    Serif,
    Monospace,
}
impl FontFamily {
    pub fn is_default(&self) -> bool {
        *self == Self::Default
    }
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WidgetRole {
    /// A noninteractive semantic container for related controls.
    Group,
    /// A document section heading.
    Heading,
    /// Toggle semantics independent of the visual primitive.
    CheckBox,
    Switch,
    ComboBox,
    ListBox,
    Option,
    Menu,
    MenuButton,
    MenuItem,
    /// A tab strip container (mygo Tabs semantics).
    TabList,
    /// One tab within a tab strip.
    Tab,
    /// A navigation landmark holding a path of links (mygo Breadcrumbs).
    Navigation,
    /// A hyperlink-like control inside a navigation path.
    Link,
    /// A read-only level indicator with a bounded value (mygo Meter).
    Meter,
    /// A work indicator, determinate or not (mygo Spinner).
    ProgressBar,
    /// A live, noninteractive status message (mygo FindBar match count).
    Status,
    /// A directly adjustable scalar or multi-axis value.
    Slider,
    /// A pair of arrows stepping a bounded value (mygo Stepper).
    SpinButton,
    /// An adjustable divider between regions (mygo Split).
    Separator,
    /// A hierarchical collection of expandable items (mygo Tree/Sidebar).
    Tree,
    /// One item in a tree or source list.
    TreeItem,
    /// A group of mutually exclusive radio buttons.
    RadioGroup,
    /// One radio button in a radio group.
    RadioButton,
    /// A compact horizontal strip of related controls (mygo FindBar).
    Toolbar,
    /// A color swatch that opens a picker (mygo ColorWell).
    ColorWell,
    /// A modal alert that needs an explicit answer (mygo AlertDialog).
    AlertDialog,
    /// Static text rendered with a composed control's interaction.
    Label,
    /// A button with a persistent pressed state.
    ToggleButton,
    /// A menu command that displays a persistent checked state.
    MenuItemCheckBox,
    List,
    ListItem,
    Table,
    TableRow,
    TableCell,
    ColumnHeader,
    TableRowHeader,
    /// A menu command with radio-button semantics.
    MenuItemRadio,
    Image,
    /// An inline alert that assistive technology announces immediately.
    Alert,
    /// A live region containing sequential messages.
    Log,
}

/// Pointer behavior of a table header or its resize handle.
#[doc(hidden)]
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TableColumnControl {
    Header {
        sortable: bool,
        movable: bool,
        #[serde(default)]
        select_all: bool,
    },
    Resize,
}

impl WidgetRole {
    pub const fn is_menu_item(self) -> bool {
        matches!(
            self,
            Self::MenuItem | Self::MenuItemCheckBox | Self::MenuItemRadio
        )
    }
}
/// Logical thumb identity for a composed two-value slider.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SliderThumb {
    Minimum,
    Maximum,
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SliderSpec {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub value: f64,
}
impl SliderSpec {
    pub fn normalize(self, value: f64) -> Option<f64> {
        if !value.is_finite()
            || !self.min.is_finite()
            || !self.max.is_finite()
            || !(self.max - self.min).is_finite()
            || self.max <= self.min
            || !self.step.is_finite()
            || self.step <= 0.
        {
            return None;
        }
        let value = value.clamp(self.min, self.max);
        if value == self.max {
            return Some(self.max);
        }
        let steps = ((value - self.min) / self.step).round();
        Some(if steps.is_finite() {
            (self.min + steps * self.step).clamp(self.min, self.max)
        } else {
            value
        })
    }
}
/// Box shadow parameters. Blur uses CSS/MyGO radius semantics (sigma = blur / 2).
/// Outer shadows exclude the node interior; inset shadows stay inside its contour.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BoxShadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
    pub opacity: f32,
}
impl BoxShadow {
    pub fn valid(self) -> bool {
        [self.offset_x, self.offset_y, self.spread]
            .into_iter()
            .all(|v| v.is_finite() && v.abs() <= 16384.)
            && self.blur.is_finite()
            && (0. ..=128.).contains(&self.blur)
            && self.opacity.is_finite()
            && (0. ..=1.).contains(&self.opacity)
    }
}
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    plico_macros::InvalidateChannels,
)]
#[serde(default)]
pub struct Style {
    /// Explicit declarations of inheritable text properties, retained for inspection.
    #[doc(hidden)]
    #[serde(default, skip_serializing_if = "crate::text_style::empty_declarations")]
    pub text_declarations: u8,
    /// Cursor requested while this control is hovered or pressed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<crate::CursorStyle>,
    /// One-based item position, full collection size, and active cursor.
    pub collection_item: Option<(usize, usize, bool)>,
    /// In-place editor hosted by a selectable collection row.
    #[serde(default, skip_serializing_if = "is_false")]
    pub collection_editor: bool,
    pub collection_search: bool,
    pub collection_multi: bool,
    pub collection_reorder: bool,
    pub collection_drag_rows: bool,
    pub collection_disclosure: bool,
    #[invalidates(SEMANTICS)]
    pub table_column_control: Option<(u64, TableColumnControl)>,
    pub table_size_probe: Option<u64>,
    /// None for unsorted, Some(false) for ascending, Some(true) for descending.
    #[invalidates(SEMANTICS)]
    pub table_sort_descending: Option<bool>,
    /// Full table column count, including virtual columns.
    #[invalidates(SEMANTICS)]
    pub table_column_count: Option<usize>,
    /// Full row count, including the header when present.
    #[invalidates(SEMANTICS)]
    pub table_row_count: Option<usize>,
    /// Zero-based position of a row or cell in its table.
    #[invalidates(SEMANTICS)]
    pub table_row_index: Option<usize>,
    /// A semantic row whose cells are siblings in a shared visual grid.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(SEMANTICS)]
    pub table_grid_row: bool,
    /// Zero-based display index of a table cell or header.
    #[invalidates(SEMANTICS)]
    pub table_column_index: Option<usize>,
    /// Route table body interactions to the cell-selection controller.
    #[serde(default)]
    #[invalidates(HIT_TEST, SEMANTICS)]
    pub table_cell_select: bool,
    /// This header row accepts context clicks, including outside the columns.
    #[serde(default)]
    #[invalidates(HIT_TEST)]
    pub table_header_menu: bool,
    /// This table or body cell accepts a secondary click for its shared menu.
    #[serde(default)]
    #[invalidates(HIT_TEST)]
    pub table_cell_menu: bool,
    /// Keep the existing table cell selection when opening a context menu.
    #[serde(default)]
    #[invalidates(HIT_TEST)]
    pub table_menu_keeps_selection: bool,
    /// Non-layout focus ring of the current table cell.
    #[invalidates(PAINT)]
    pub table_cell_cursor: Option<Color>,
    /// Axis of a focusable pane divider's resize grip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(PAINT, HIT_TEST, SEMANTICS)]
    pub split_axis: Option<crate::SplitAxis>,
    #[serde(default, skip_serializing_if = "crate::LayoutStyle::is_default")]
    #[invalidates(layout as geometry_style, LAYOUT, HIT_TEST, SEMANTICS)]
    #[invalidates(layout as text_underline, PAINT)]
    #[invalidates(layout as current_page, SEMANTICS)]
    pub layout: crate::LayoutStyle,
    /// Starts a read-only text selection scope for descendant paragraphs.
    #[invalidates(HIT_TEST)]
    pub selectable: bool,
    /// Read-only text decoration excluded from ancestor selection scopes.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(HIT_TEST, SEMANTICS)]
    pub selection_excluded: bool,
    /// One-based level of a semantic heading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(SEMANTICS)]
    pub heading_level: Option<u8>,
    /// Gaussian backdrop sigma in logical pixels, capped at 64.
    #[invalidates(PAINT)]
    pub backdrop_blur: f32,
    /// Gaussian foreground sigma in logical pixels; zero disables filtering.
    #[invalidates(PAINT)]
    pub foreground_blur: f32,
    /// Continuous-corner easing in 0..=1, defaulting to 1; zero selects circular arcs.
    #[invalidates(PAINT)]
    pub corner_smoothing: f32,
    /// Optional outer shadow; changing it only invalidates paint.
    #[invalidates(PAINT)]
    pub shadow: Option<BoxShadow>,
    /// Broad ambient shadow beneath the primary contact shadow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(PAINT)]
    pub ambient_shadow: Option<BoxShadow>,
    /// Inner shadow above the background, clipped to the continuous border contour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(PAINT)]
    pub inset_shadow: Option<BoxShadow>,
    /// Keep this node at least this far below its scroll port's top while its
    /// containing block is in view (CSS sticky, top inset). `None` is static.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(LAYOUT, PAINT)]
    pub sticky_top: Option<f32>,
    /// Distance to maintain above the bottom of the vertical scroll port.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(LAYOUT, PAINT, HIT_TEST, SEMANTICS)]
    pub sticky_bottom: Option<f32>,
    /// Keep this node at its scroll port's leading inline edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(LAYOUT, PAINT, HIT_TEST, SEMANTICS)]
    pub sticky_inline_start: Option<f32>,
    /// Keep this node at its scroll port's trailing inline edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(LAYOUT, PAINT, HIT_TEST, SEMANTICS)]
    pub sticky_inline_end: Option<f32>,
    /// Units for the four sticky distances. Unmarked edges use logical pixels.
    #[serde(default, skip_serializing_if = "crate::StickyPercent::is_empty")]
    #[invalidates(LAYOUT, PAINT, HIT_TEST, SEMANTICS)]
    pub sticky_percent: crate::StickyPercent,
    /// Let a following sticky sibling push this node away. Sectioned virtual
    /// lists enable it; ordinary CSS-like sticky nodes remain independent.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(LAYOUT, PAINT)]
    pub sticky_push: bool,
    /// Background tint alpha, independent of child opacity.
    #[invalidates(PAINT)]
    pub background_alpha: f32,
    /// Border tint alpha, independent of child opacity. Invalidated via
    /// `border_color`'s property bit so `StyleProperties` stays within 128 bits.
    #[serde(default = "default_alpha_one")]
    pub border_alpha: f32,
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(PAINT)]
    pub image_cover: bool,
    #[serde(default, skip_serializing_if = "crate::ImagePlacement::is_default")]
    #[invalidates(PAINT)]
    pub image_placement: crate::ImagePlacement,
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(HIT_TEST, SEMANTICS)]
    pub component_tooltip: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(HIT_TEST, SEMANTICS)]
    pub instant_tooltip: Option<crate::widgets::InstantTooltip>,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub width: Option<f32>,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub height: Option<f32>,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub width_percent: Option<f32>,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub height_percent: Option<f32>,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub min_width: Option<f32>,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub min_height: Option<f32>,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub max_width: Option<f32>,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub max_height: Option<f32>,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub grow: f32,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub shrink: f32,
    /// Fill the containing block without participating in normal layout.
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub overlay: bool,
    /// Local absolute position in logical pixels; unlike overlay, this is not a portal.
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub absolute: Option<[f32; 2]>,
    /// Portable anchor identity on a trigger.
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub anchor_id: Option<u64>,
    #[invalidates(SEMANTICS)]
    pub role: Option<WidgetRole>,
    /// Whether an otherwise focusable control participates in sequential Tab
    /// navigation. Pointer-only subcontrols such as a tree disclosure arrow
    /// keep activation without becoming a second keyboard stop.
    #[serde(default = "control_chrome_default")]
    #[invalidates(SEMANTICS)]
    pub tab_stop: bool,
    /// Keep a purely visual implementation subtree out of the accessibility
    /// projection while its composed parent owns the semantic contract.
    #[serde(default)]
    #[invalidates(SEMANTICS)]
    pub semantic_hidden: bool,
    /// Zero-based logical depth for a visible tree item. Hosts use this for
    /// parent/child keyboard traversal independently of visual indentation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(SEMANTICS)]
    pub tree_depth: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(SEMANTICS)]
    pub focus_axis: Option<FocusAxis>,
    /// Arrow/type-ahead focus movement also activates the destination. Source
    /// list sidebars use this to move application-owned selection; ordinary
    /// trees leave selection independent from focus.
    #[serde(default)]
    #[invalidates(SEMANTICS)]
    pub selection_follows_focus: bool,
    /// A sidebar's tree container owns focus for its selected item.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(HIT_TEST, SEMANTICS)]
    pub sidebar_owner: bool,
    /// Position this overlay beside the corresponding trigger.
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub popup_anchor: Option<u64>,
    /// An anchored suggestion list shares its editor's focus and input scope.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(HIT_TEST, SEMANTICS)]
    pub popup_keeps_focus: bool,
    /// Suggestion owner when the popup is positioned against a surrounding field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(HIT_TEST, SEMANTICS)]
    pub input_suggestion_anchor: Option<u64>,
    /// Surface Backspace as input navigation if the editor is empty.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(HIT_TEST)]
    pub input_empty_backspace: bool,
    pub input_cancel_on_escape: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(SEMANTICS)]
    pub input_search: bool,
    /// Approximate numeric metadata for a text editor that applies its own steps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(SEMANTICS)]
    pub input_numeric_range: Option<crate::NumericTextRange>,
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(SEMANTICS)]
    pub input_invalid: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub input_clear_on_escape: bool,
    /// Clicking this composite field's frame focuses its editor child.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(HIT_TEST)]
    pub input_field_focus: bool,
    /// Pressing this control preserves the current keyboard editor.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(HIT_TEST)]
    pub pointer_keeps_focus: bool,
    /// This control handles held pointer motion itself.
    #[serde(default, skip_serializing_if = "is_false")]
    pub tracks_pointer_drag: bool,
    /// Receive localized gestures. The bool also claims scroll/pan deltas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(HIT_TEST)]
    pub gesture_input: Option<bool>,
    /// Declared drag axis for touch arbitration with an enclosing scrollport.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(HIT_TEST)]
    pub pointer_drag_axis: Option<crate::SplitAxis>,
    /// Use a completed pointer double click or unmodified Enter for activation.
    pub double_click_activation: bool,
    /// A layout handles clicks on its noninteractive content.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(HIT_TEST, SEMANTICS, PAINT)]
    pub clickable_layout: bool,
    /// A visible anchored panel that does not participate in input.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[invalidates(HIT_TEST, SEMANTICS)]
    pub popup_preview: bool,
    /// Use the liquid menu or listbox placement and item treatment.
    #[serde(default)]
    #[invalidates(LAYOUT, PAINT, HIT_TEST)]
    pub liquid_popup: bool,
    #[serde(default)]
    #[invalidates(LAYOUT, HIT_TEST)]
    pub popup_over_anchor: bool,
    /// Animate an anchored glass surface in the host's retained presentation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[invalidates(PAINT)]
    pub popup_motion: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[invalidates(HIT_TEST)]
    pub native_menu_trigger: bool,
    #[invalidates(SEMANTICS, HIT_TEST)]
    pub modal_open: bool,
    #[invalidates(HIT_TEST)]
    pub dismiss_on_escape: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(HIT_TEST)]
    pub dismiss_on_focused_escape: bool,
    #[invalidates(HIT_TEST)]
    pub dismiss_on_backdrop: bool,
    /// Host wake deadline for removing an exiting modal (in injected-clock ms).
    pub presence_until_ms: Option<u64>,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub wrap: bool,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub clip: bool,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub scroll_y: bool,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub scroll_x: bool,
    /// Allow direct touch to pull beyond this scrollport's edges.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[invalidates(HIT_TEST)]
    pub scroll_overscroll: bool,
    /// Whether the app is processing a pull-to-refresh request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(HIT_TEST, PAINT)]
    pub pull_refresh: Option<bool>,
    /// Follow growing content while the host scroll position remains at its end.
    #[invalidates(HIT_TEST)]
    pub follow_end: bool,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub align: Option<Align>,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub justify: Option<Justify>,
    #[invalidates(MEASURE, LAYOUT, PAINT, SEMANTICS)]
    pub font_weight: u16,
    #[serde(default, skip_serializing_if = "FontFamily::is_default")]
    #[invalidates(MEASURE, LAYOUT, PAINT, SEMANTICS)]
    pub font_family: FontFamily,
    #[invalidates(PAINT)]
    pub opacity: f32,
    /// Presentation offset in logical pixels from the resting layout.
    #[invalidates(TRANSFORM, HIT_TEST, PAINT, SEMANTICS)]
    pub translate: [f32; 2],
    /// Paint-only scale around the center of the border box.
    #[invalidates(TRANSFORM, HIT_TEST, PAINT, SEMANTICS)]
    pub scale: [f32; 2],
    #[invalidates(radius as corner_recipe, PAINT)]
    pub radius: f32,
    /// Optional per-corner radii overriding uniform `radius`. Invalidated via
    /// `radius`'s `corner_recipe`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radii: Option<CornerRadii>,
    /// Tween explicit dimensions, spacing and paint properties; zero snaps.
    #[invalidates(PAINT)]
    pub transition_ms: u16,
    #[invalidates(PAINT)]
    pub enter_from: Option<Presentation>,
    #[invalidates(LAYOUT, HIT_TEST, SEMANTICS)]
    pub gap: f32,
    #[invalidates(padding as horizontal_padding, LAYOUT, HIT_TEST, SEMANTICS)]
    #[invalidates(padding as vertical_padding, LAYOUT, HIT_TEST, SEMANTICS)]
    pub padding: f32,
    #[invalidates(padding_x as horizontal_padding, LAYOUT, HIT_TEST, SEMANTICS)]
    pub padding_x: Option<f32>,
    #[invalidates(padding_y as vertical_padding, LAYOUT, HIT_TEST, SEMANTICS)]
    pub padding_y: Option<f32>,
    #[invalidates(border_width as resolved_border_widths, LAYOUT, HIT_TEST, SEMANTICS, PAINT)]
    pub border_width: f32,
    /// Optional per-side border widths `[top, right, bottom, left]` overriding
    /// uniform `border_width`. Invalidated via `border_width`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_edges: Option<[f32; 4]>,
    #[invalidates(PAINT)]
    #[invalidates(border_color as border_paint_key, PAINT)]
    pub border_color: Color,
    /// Optional color overrides `[top, right, bottom, left]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_edge_colors: Option<[Option<Color>; 4]>,
    #[invalidates(PAINT)]
    pub hover_background: Option<Color>,
    #[invalidates(PAINT)]
    pub pressed_background: Option<Color>,
    #[invalidates(MEASURE, LAYOUT, PAINT, SEMANTICS)]
    #[invalidates(font_size as typography_key, MEASURE, LAYOUT, PAINT, SEMANTICS)]
    pub font_size: u16,
    /// Optional line height `(value, is_relative_multiplier)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_height: Option<(f32, bool)>,
    /// Extra tracking between glyphs in logical pixels.
    #[serde(default)]
    pub letter_spacing: f32,
    /// Enable OpenType tabular figures (`tnum`) so digits align in columns.
    #[serde(default, skip_serializing_if = "is_false")]
    pub tabular_nums: bool,
    /// Keep this paragraph on one line and paint an ellipsis at its width limit.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(MEASURE, LAYOUT, PAINT, SEMANTICS)]
    pub text_ellipsis: bool,
    /// Keep text at its intrinsic width, preserving explicit line breaks.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(MEASURE, LAYOUT, PAINT, SEMANTICS)]
    pub text_no_wrap: bool,
    /// Horizontal alignment of each shaped line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(PAINT)]
    pub text_align: Option<Align>,
    #[invalidates(PAINT)]
    pub foreground: Color,
    #[invalidates(PAINT)]
    #[invalidates(background as background_gradient_key, PAINT)]
    pub background: Option<Color>,
    /// Optional linear gradient background painted over the node's box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_gradient: Option<LinearGradient>,
    #[invalidates(PAINT, SEMANTICS, HIT_TEST)]
    pub disabled: bool,
    /// Styled composite button; native hosts may animate its disabled attenuation.
    #[invalidates(PAINT)]
    pub styled_button: bool,
    /// A child material supplies the surface. Keep focus/semantics but suppress inferred button fills.
    #[serde(default)]
    #[invalidates(PAINT)]
    pub material_background: bool,
    /// Retain native input semantics without built-in control painting.
    /// Frontends can supply their own visuals around a range editing surface.
    #[serde(default = "control_chrome_default")]
    #[invalidates(LAYOUT, PAINT)]
    pub control_chrome: bool,
    /// A custom toggle face draws its own keyboard-focus indicator.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(PAINT)]
    pub suppress_focus_ring: bool,
    /// Distance from the control edge to the inside edge of its keyboard focus ring.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(PAINT)]
    pub focus_ring_offset: Option<f32>,
    /// Override the theme color for this control's keyboard focus ring.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(PAINT)]
    pub focus_ring_color: Option<Color>,
    /// Width of a custom thumb that preserves its grab offset. The track spans the full control.
    #[serde(default)]
    #[invalidates(HIT_TEST)]
    pub slider_grab_width: Option<f32>,
    #[invalidates(PAINT, SEMANTICS)]
    pub checked: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(PAINT, SEMANTICS)]
    pub check_mixed: bool,
    /// Width and height of a square checkbox without a painted label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(LAYOUT, PAINT, HIT_TEST)]
    pub checkbox_indicator_size: Option<f32>,
    /// A checkbox that reports its state without accepting activation.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(HIT_TEST, SEMANTICS)]
    pub checkbox_read_only: bool,
    #[invalidates(PAINT, SEMANTICS)]
    #[invalidates(input_revision as input_read_only, PAINT, SEMANTICS)]
    #[invalidates(input_revision as input_no_wrap, PAINT)]
    pub input_revision: u64,
    #[invalidates(input_navigation as input_navigation, HIT_TEST)]
    pub input_navigation: bool,
    /// Route find-field traversal and dismissal keys through InputResponse.
    #[serde(default, skip_serializing_if = "is_false")]
    #[invalidates(HIT_TEST)]
    pub input_find_navigation: bool,
    /// Explicit native password reveal; does not expose secrets in snapshots.
    #[serde(default)]
    #[invalidates(PAINT)]
    #[invalidates(input_password_visible as input_ime_disabled, PAINT)]
    pub input_password_visible: bool,
    /// Keep direct typing and paste available while disabling IME composition.
    #[serde(default, skip_serializing_if = "is_false")]
    pub input_ime_disabled: bool,
    #[invalidates(PAINT)]
    pub shader_revision: u64,
    #[invalidates(PAINT, SEMANTICS)]
    pub numeric_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(PAINT, SEMANTICS)]
    pub slider: Option<SliderSpec>,
    /// Connect a focusable semantic thumb to its containing range slider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[invalidates(HIT_TEST, SEMANTICS)]
    pub slider_thumb: Option<SliderThumb>,
    #[invalidates(SEMANTICS)]
    pub selected: Option<bool>,
    #[invalidates(SEMANTICS)]
    pub expanded: Option<bool>,
    /// A text editor that remains selectable. Shares the input revision's invalidation.
    #[serde(default, skip_serializing_if = "is_false")]
    pub input_read_only: bool,
    /// Preserve hard line breaks while disabling soft wrapping in a text area.
    #[serde(default, skip_serializing_if = "is_false")]
    pub input_no_wrap: bool,
}
fn control_chrome_default() -> bool {
    true
}
impl Default for Style {
    fn default() -> Self {
        Self {
            collection_item: None,
            collection_editor: false,
            collection_search: false,
            collection_multi: false,
            collection_reorder: false,
            collection_drag_rows: false,
            collection_disclosure: false,
            table_column_control: None,
            table_size_probe: None,
            table_sort_descending: None,
            table_column_count: None,
            table_row_count: None,
            table_row_index: None,
            table_grid_row: false,
            table_column_index: None,
            table_cell_select: false,
            table_header_menu: false,
            table_cell_menu: false,
            table_menu_keeps_selection: false,
            table_cell_cursor: None,
            split_axis: None,
            layout: Default::default(),
            selectable: false,
            selection_excluded: false,
            heading_level: None,
            backdrop_blur: 0.,
            foreground_blur: 0.,
            corner_smoothing: 1.,
            shadow: None,
            ambient_shadow: None,
            inset_shadow: None,
            sticky_top: None,
            sticky_bottom: None,
            sticky_inline_start: None,
            sticky_inline_end: None,
            sticky_percent: Default::default(),
            sticky_push: false,
            background_alpha: 1.,
            border_alpha: 1.,
            image_cover: false,
            image_placement: Default::default(),
            component_tooltip: false,
            instant_tooltip: None,
            width: None,
            height: None,
            width_percent: None,
            height_percent: None,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            grow: 0.,
            shrink: 1.,
            overlay: false,
            absolute: None,
            anchor_id: None,
            role: None,
            tab_stop: true,
            semantic_hidden: false,
            tree_depth: None,
            focus_axis: None,
            selection_follows_focus: false,
            sidebar_owner: false,
            popup_anchor: None,
            popup_keeps_focus: false,
            input_suggestion_anchor: None,
            input_empty_backspace: false,
            input_cancel_on_escape: false,
            input_search: false,
            input_numeric_range: None,
            input_invalid: false,
            input_clear_on_escape: false,
            input_field_focus: false,
            pointer_keeps_focus: false,
            tracks_pointer_drag: false,
            gesture_input: None,
            pointer_drag_axis: None,
            double_click_activation: false,
            clickable_layout: false,
            popup_preview: false,
            liquid_popup: false,
            popup_over_anchor: false,
            popup_motion: false,
            native_menu_trigger: false,
            modal_open: false,
            dismiss_on_escape: true,
            dismiss_on_focused_escape: false,
            dismiss_on_backdrop: true,
            presence_until_ms: None,
            wrap: false,
            clip: false,
            scroll_y: false,
            scroll_x: false,
            scroll_overscroll: false,
            pull_refresh: None,
            follow_end: false,
            align: None,
            justify: None,
            font_weight: 400,
            text_declarations: 0,
            font_family: FontFamily::Default,
            opacity: 1.,
            translate: [0., 0.],
            scale: [1., 1.],
            radius: 0.,
            corner_radii: None,
            transition_ms: 0,
            enter_from: None,
            gap: 0.,
            padding: 0.,
            padding_x: None,
            padding_y: None,
            border_width: 0.,
            border_edges: None,
            border_color: Color::Border,
            border_edge_colors: None,
            hover_background: None,
            pressed_background: None,
            font_size: 16,
            line_height: None,
            letter_spacing: 0.,
            tabular_nums: false,
            text_ellipsis: false,
            text_no_wrap: false,
            text_align: None,
            foreground: Color::Foreground,
            background: None,
            background_gradient: None,
            disabled: false,
            styled_button: false,
            material_background: false,
            cursor: None,
            control_chrome: true,
            suppress_focus_ring: false,
            focus_ring_offset: None,
            focus_ring_color: None,
            slider_grab_width: None,
            checked: false,
            check_mixed: false,
            checkbox_indicator_size: None,
            checkbox_read_only: false,
            input_revision: 0,
            input_read_only: false,
            input_no_wrap: false,
            input_navigation: false,
            input_find_navigation: false,
            input_password_visible: false,
            input_ime_disabled: false,
            shader_revision: 0,
            numeric_revision: 0,
            slider: None,
            slider_thumb: None,
            selected: None,
            expanded: None,
        }
    }
}
impl Style {
    fn input_navigation(self) -> (bool, usize) {
        (self.input_navigation, self.layout.input_max_length)
    }

    fn input_ime_disabled(self) -> bool {
        self.input_ime_disabled
    }
    fn input_read_only(self) -> bool {
        self.input_read_only
    }

    fn input_no_wrap(self) -> (bool, Option<f32>, Option<Color>) {
        (
            self.input_no_wrap,
            self.layout.input_caret_width,
            self.layout.input_placeholder_color,
        )
    }

    #[doc(hidden)]
    pub fn uses_toolbar_overflow(self) -> bool {
        self.role == Some(WidgetRole::Toolbar)
            && self.focus_axis == Some(FocusAxis::HorizontalWrapRoving)
            && self
                .layout
                .flex_wrap
                .map_or(!self.wrap, |wrap| wrap == crate::FlexWrap::NoWrap)
    }

    fn geometry_style(self) -> crate::LayoutStyle {
        crate::LayoutStyle {
            text_underline: false,
            current_page: false,
            input_caret_width: None,
            input_placeholder_color: None,
            input_max_length: 0,
            joined_edge: None,
            ..self.layout
        }
    }

    fn corner_recipe(self) -> (f32, Option<CornerRadii>, Option<JoinedEdge>) {
        (self.radius, self.corner_radii, self.layout.joined_edge)
    }

    /// Resolve per-side border widths `[top, right, bottom, left]`.
    pub fn resolved_border_widths(self) -> [f32; 4] {
        self.border_edges.unwrap_or([self.border_width; 4])
    }

    pub(crate) fn set_border(&mut self, width: f32, color: Color) {
        self.border_width = width;
        self.border_edges = None;
        self.border_color = color;
        self.border_edge_colors = None;
    }

    pub(crate) fn set_border_edges(&mut self, widths: [f32; 4], color: Color) {
        self.border_edges = Some(widths);
        self.border_color = color;
        self.border_edge_colors = None;
    }

    pub(crate) fn set_border_side(&mut self, side: usize, width: f32, color: Color) {
        self.border_edges.get_or_insert([self.border_width; 4])[side] = width;
        self.border_edge_colors.get_or_insert([None; 4])[side] = Some(color);
    }

    /// Whether any border side has a positive width.
    pub fn has_border(self) -> bool {
        self.resolved_border_widths().iter().any(|&w| w > 0.)
    }

    fn typography_key(self) -> (Option<(u32, bool)>, u32, bool) {
        (
            self.line_height.map(|(v, rel)| (v.to_bits(), rel)),
            self.letter_spacing.to_bits(),
            self.tabular_nums,
        )
    }

    fn background_gradient_key(self) -> Option<(u32, Color, Color)> {
        self.background_gradient
            .map(|g| (g.angle_deg.to_bits(), g.start, g.end))
    }

    /// Whether the paragraph has a continuous underline.
    pub fn text_underline(self) -> bool {
        self.layout.text_underline
    }

    /// Whether this node represents the current page in a navigation group.
    pub fn current_page(self) -> bool {
        self.layout.current_page
    }

    pub fn horizontal_padding(self) -> f32 {
        self.padding_x.unwrap_or(self.padding)
    }
    pub fn vertical_padding(self) -> f32 {
        self.padding_y.unwrap_or(self.padding)
    }
    pub fn valid(self) -> bool {
        self.layout.valid()
            && self.width.is_none_or(|n| n.is_finite() && n >= 0.)
            && self.height.is_none_or(|n| n.is_finite() && n >= 0.)
            && [
                self.width_percent,
                self.height_percent,
                self.min_width,
                self.min_height,
                self.max_width,
                self.max_height,
                self.padding_x,
                self.padding_y,
                self.slider_grab_width,
            ]
            .into_iter()
            .all(|v| v.is_none_or(|v| v.is_finite() && v >= 0.))
            && self
                .absolute
                .is_none_or(|p| p.iter().all(|v| v.is_finite()))
            && self.grow.is_finite()
            && self.grow >= 0.
            && self.shrink.is_finite()
            && self.shrink >= 0.
            && (100..=900).contains(&self.font_weight)
            && self.backdrop_blur.is_finite()
            && (0. ..=64.).contains(&self.backdrop_blur)
            && self.foreground_blur.is_finite()
            && (0. ..=64.).contains(&self.foreground_blur)
            && self.corner_smoothing.is_finite()
            && (0. ..=1.).contains(&self.corner_smoothing)
            && self.shadow.is_none_or(BoxShadow::valid)
            && self.ambient_shadow.is_none_or(BoxShadow::valid)
            && self.inset_shadow.is_none_or(BoxShadow::valid)
            && self.background_alpha.is_finite()
            && (0. ..=1.).contains(&self.background_alpha)
            && self.border_alpha.is_finite()
            && (0. ..=1.).contains(&self.border_alpha)
            && self.enter_from.is_none_or(Presentation::valid)
            && self.opacity.is_finite()
            && (0. ..=1.).contains(&self.opacity)
            && self.translate.iter().all(|v| v.is_finite())
            && self.scale.iter().all(|v| v.is_finite() && *v >= 0.)
            && self.radius.is_finite()
            && self.radius >= 0.
            && self.corner_radii.is_none_or(CornerRadii::valid)
            && self.gap.is_finite()
            && self.gap >= 0.
            && self.padding.is_finite()
            && self.padding >= 0.
            && self.border_width.is_finite()
            && self.border_width >= 0.
            && self
                .border_edges
                .is_none_or(|edges| edges.into_iter().all(|w| w.is_finite() && w >= 0.))
            && self.font_size > 0
            && self
                .line_height
                .is_none_or(|(v, _)| v.is_finite() && v > 0.)
            && self.letter_spacing.is_finite()
            && self.background_gradient.is_none_or(LinearGradient::valid)
    }
    fn border_paint_key(self) -> (u32, Option<[Option<Color>; 4]>) {
        (self.border_alpha.to_bits(), self.border_edge_colors)
    }
    pub(crate) fn themed(self, kind: Kind) -> bool {
        (self.has_border() && !matches!(self.border_color, Color::Literal(_)))
            || self.border_edge_colors.is_some_and(|colors| {
                colors
                    .into_iter()
                    .flatten()
                    .any(|c| !matches!(c, Color::Literal(_)))
            })
            || kind.leaf() && !matches!(self.foreground, Color::Literal(_))
            || self
                .background
                .is_some_and(|c| !matches!(c, Color::Literal(_)))
            || self.background_gradient.is_some_and(|g| {
                !matches!(g.start, Color::Literal(_)) || !matches!(g.end, Color::Literal(_))
            })
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FrameStats {
    pub visited: usize,
    /// Memo scopes whose dependency and declaration context were unchanged.
    pub memo_hits: usize,
    /// Retained nodes kept alive without re-running their declaration closures.
    pub memo_nodes: usize,
    pub created: usize,
    pub reused: usize,
    pub removed: usize,
    pub text_writes: usize,
    pub measure_calls: usize,
    pub layout_runs: usize,
    pub paint_updates: usize,
    pub order_changes: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, snafu::Snafu)]
pub enum FrameError {
    #[snafu(display("duplicate UI key {key:?} under {parent:?}"))]
    DuplicateKey { parent: Entity, key: Key },
    #[snafu(display("UI style has an invalid size or font"))]
    InvalidStyle,
    #[snafu(display("interactive controls cannot be nested inside a composite button"))]
    NestedControl,
    #[snafu(display("viewport width must be finite and positive"))]
    InvalidViewport,
    #[snafu(display("UI frame counter exhausted"))]
    EpochExhausted,
    #[snafu(display("declarations did not settle after eight passes"))]
    DidNotSettle,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct MeasureKey {
    pub text_revision: u64,
    pub font_size: u16,
    pub available: f32,
    pub width: Option<f32>,
    pub padding: f32,
    pub padding_y: f32,
    pub height: Option<f32>,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct LayoutKey {
    pub flow_count: usize,
    pub width: f32,
    pub height: Option<f32>,
    pub gap: f32,
    pub padding: f32,
    pub padding_y: f32,
}
/// A styled UTF-8 range within one shaped paragraph. Later spans override earlier ones.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TextSpan {
    pub range: std::ops::Range<usize>,
    pub weight: u16,
    pub italic: bool,
    /// Font size as a percentage of the paragraph size. None inherits the paragraph size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size_percent: Option<u16>,
    /// Draw a line through the glyphs in this span.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strikethrough: bool,
    pub color: Option<Color>,
}
impl TextSpan {
    pub fn valid_for(&self, text: &str) -> bool {
        self.range.start <= self.range.end
            && self.range.end <= text.len()
            && text.is_char_boundary(self.range.start)
            && text.is_char_boundary(self.range.end)
            && (1..=1000).contains(&self.weight)
            && self.font_size_percent != Some(0)
    }
}
pub(crate) struct Node {
    pub identity: Identity,
    pub kind: Kind,
    pub style: Style,
    /// Cached validation result for the retained style, including rejected frames.
    pub style_valid: bool,
    pub text: String,
    pub semantic_label: Option<Box<str>>,
    pub semantic_description: Option<Entity>,
    pub field_binding: Option<Box<FieldBinding>>,
    pub text_revision: u64,
    pub spans: Vec<TextSpan>,
    pub grid: Option<crate::GridTemplate>,
    pub shader: Option<crate::ShaderParams>,
    pub numeric: Option<crate::NumericRange>,
    pub children: Vec<Entity>,
    pub declared_children: usize,
    pub touched: u64,
    pub auto: u32,
    pub scroll_observed: std::cell::Cell<[bool; 2]>,
    pub horizontal_pan: bool,
    pub context_menu: bool,
    pub wake_at: Option<std::time::Duration>,
    pub animation_requested: bool,
    pub retained_exit: bool,
    pub order_dirty: bool,
    /// Invalidation accumulated where declarations mutate the node, drained by
    /// the commit pass. Replaces a retained style snapshot per node.
    pub pending_changes: Changes,
    pub pending_properties: StyleProperties,
    pub paint_size: Option<Size>,
    pub measure_key: Option<MeasureKey>,
    pub layout_key: Option<LayoutKey>,
    pub size: Size,
}
impl Node {
    pub(crate) fn set_semantic_label(&mut self, label: &str) {
        if self.semantic_label.as_deref().unwrap_or("") != label {
            self.semantic_label = (!label.is_empty()).then(|| label.into());
            self.pending_changes |= Changes::SEMANTICS;
        }
    }

    pub(crate) fn set_numeric(&mut self, range: Option<crate::NumericRange>, changes: Changes) {
        if self.numeric != range {
            self.numeric = range;
            self.style.numeric_revision = self.style.numeric_revision.wrapping_add(1);
            self.pending_changes |= changes | Changes::SEMANTICS;
        }
    }

    pub fn new(identity: Identity, kind: Kind) -> Self {
        Self {
            identity,
            kind,
            style: Style::default(),
            style_valid: true,
            text: String::new(),
            semantic_label: None,
            semantic_description: None,
            field_binding: None,
            text_revision: 0,
            spans: Vec::new(),
            grid: None,
            shader: None,
            numeric: None,
            children: Vec::new(),
            declared_children: 0,
            touched: 0,
            auto: 0,
            scroll_observed: std::cell::Cell::new([false; 2]),
            horizontal_pan: false,
            context_menu: false,
            wake_at: None,
            animation_requested: false,
            retained_exit: false,
            order_dirty: true,
            // A fresh node paints for the first time: every channel is stale.
            pending_changes: Changes::LAYOUT
                | Changes::PAINT
                | Changes::SEMANTICS
                | Changes::HIT_TEST
                | Changes::MEASURE,
            pending_properties: StyleProperties::all(),
            paint_size: None,
            measure_key: None,
            layout_key: None,
            size: Size::default(),
        }
    }
}
pub struct NodeRef<'a> {
    pub entity: Entity,
    pub kind: Kind,
    /// Inspection text, including explicit names on composed controls.
    pub text: &'a str,
    pub semantic_label: Option<&'a str>,
    /// Declaration payload consumed by the renderer, excluding semantic-only names.
    pub content: &'a str,
    pub spans: &'a [TextSpan],
    pub grid: Option<&'a crate::GridTemplate>,
    pub shader: Option<&'a crate::ShaderParams>,
    pub numeric: Option<crate::NumericRange>,
    pub semantic_description: Option<Entity>,
    /// A caption activates this field control when clicked.
    pub label_target: Option<Entity>,
    pub field_control: bool,
    pub field_error: Option<Entity>,
    pub field_hint: Option<Entity>,
    pub style: Style,
    pub size: Size,
    pub children: &'a [Entity],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FieldBinding {
    Caption {
        control: Option<Entity>,
        disabled: bool,
        form: Option<Entity>,
    },
    Control {
        name_from: Option<Entity>,
        error: Option<Entity>,
        hint: Option<Entity>,
        invalid: bool,
    },
}

bitflags::bitflags! {
    /// Per-declaration requests and invalidations. VIEW requests a settling pass;
    /// the other bits describe diff results, not application-maintained flags.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
    pub struct Changes: u16 {
        const VIEW = 1 << 0;
        const LAYOUT = 1 << 1;
        const PAINT = 1 << 2;
        const SEMANTICS = 1 << 3;
        /// Schedule a future frame; never causes a same-frame settling pass.
        const ANIMATE = 1 << 4;
        const STRUCTURE = 1 << 5;
        /// Text shaping/measurement inputs changed, distinct from other layout.
        const MEASURE = 1 << 6;
        /// Presentation geometry changed without changing layout geometry.
        const TRANSFORM = 1 << 7;
        /// Input eligibility/routing or presented hit geometry changed.
        const HIT_TEST = 1 << 8;
    }
}

/// Path-addressed input events no declaration consumed in a settled pass.
#[derive(Debug, Default)]
pub struct UnmatchedPaths {
    pub clicks: Vec<Vec<crate::PathKey>>,
    pub values: Vec<(Vec<crate::PathKey>, f64)>,
}
/// Final per-node invalidation after one declaration, before host reconciliation.
#[derive(Debug, Clone, Copy)]
pub struct NodeChange {
    pub entity: crate::Entity,
    pub changes: Changes,
    /// Exact style inputs changed, unioned across settling passes.
    pub properties: StyleProperties,
}

/// Everything an incremental backend needs from one settled frame.
///
/// The engine aggregates per-pass journals into this snapshot; taking it
/// consumes it, so a backend sees each change exactly once. New nodes always
/// appear in `changes` with every channel set — a backend never needs to
/// diff mounts against the arena. `removed` accumulates across the passes of
/// a settle loop; `reordered` children are reported through `STRUCTURE` on
/// the parent.
#[derive(Debug, Clone, Default)]
pub struct FrameDelta {
    /// Live nodes whose kind, style, text, order or children changed, with
    /// the union of change channels across settle passes.
    pub changes: Vec<NodeChange>,
    /// Entities unmounted since the last take.
    pub removed: Vec<crate::Entity>,
    /// The frame-wide change union; `VIEW` is cleared (the settle loop ended).
    pub frame: Changes,
}
