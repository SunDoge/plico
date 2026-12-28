//! The property order is part of the bytecode ABI. Append new variants.
//! The same target list drives both the script API and validation of raw specs.
use super::rich_text::{UiHighlight, UiLink, UiTextSpan};
use super::values::*;
use super::{UiAlign, UiColor, UiJustify, UiKind};
use tyle::Tyle;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Builder {
    Layout,
    Scroll,
    Grid,
    Text,
    Button,
    Box,
    Toggle,
    Input,
}

impl UiKind {
    pub(super) fn is_layout(&self) -> bool {
        matches!(
            self.builder(),
            Some(Builder::Layout | Builder::Scroll | Builder::Grid)
        )
    }

    fn builder(&self) -> Option<Builder> {
        Some(match self {
            Self::Column | Self::Row => Builder::Layout,
            Self::Scroll => Builder::Scroll,
            Self::Grid => Builder::Grid,
            Self::Input { .. } => Builder::Input,
            Self::Text { .. } => Builder::Text,
            Self::Button { .. } => Builder::Button,
            Self::Spacer | Self::Divider | Self::Box => Builder::Box,
            Self::Checkbox { .. } | Self::Switch { .. } => Builder::Toggle,
            // Each uses LayoutBuilder to open a scope but accepts no styles.
            Self::Each { .. } => return None,
        })
    }
}

fn valid_tracks(tracks: &[UiTrack]) -> bool {
    tracks.len() <= 1024 && tracks.iter().all(|t| t.native().valid())
}

// Common box-style setters share these targets. Variant-specific targets
// replace the list. Value checks run for raw specs and generated methods alike.
#[derive(Tyle, plico_macros::TyleProperties)]
#[builder(Layout, Scroll, Grid, Button, Box, Input)]
#[native_builder(
    Input = plico_tree::widgets::TextInput<'a>,
    Layout = plico_tree::widgets::Flex,
    Scroll = plico_tree::widgets::Scroll,
    Grid = plico_tree::widgets::Grid,
    Box = plico_tree::widgets::BoxBuilder,
    Text = plico_tree::widgets::Text<'a>,
    Button = plico_tree::widgets::Button<'a>,
    Toggle = plico_tree::widgets::Toggle<'a>
)]
pub(crate) enum UiProperty {
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Toggle, check = length(*value))]
    Gap(f32),
    #[builder(check = length(*value))]
    Padding(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Toggle, check = length(*value))]
    Width(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Toggle, check = length(*value))]
    Height(f32),
    #[builder(check = length(*value))]
    Square(f32),
    WidthFull,
    HeightFull,
    #[builder(check = length(*value))]
    Radius(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Text, check = length(*value))]
    Grow(f32),
    #[builder(Layout, Text, Button, Input, Toggle, check = positive(*value))]
    FontSize(f32),
    #[builder(Text, Button, check = (1..=1000).contains(value))]
    Weight(u16),
    Background(UiColor),
    #[builder(Layout, Text, Button, Input, name = "color")]
    #[apply(Layout = b.text_color(value.native()), Button = b.text_color(value.native()))]
    Foreground(UiColor),
    Align(UiAlign),
    Justify(UiJustify),
    #[builder(Button)]
    Primary,
    #[builder(Button)]
    Ghost,
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Toggle)]
    Disabled(bool),
    #[builder(check = length(*value))]
    Shrink(f32),
    #[builder(check = length(*value))]
    PaddingX(f32),
    #[builder(check = length(*width))]
    Border {
        width: f32,
        color: UiColor,
    },
    #[builder(check = x.is_finite() && y.is_finite() && length(*blur) && unit(*opacity))]
    #[apply(all = b.elevation(shadow(*color, *x, *y, *blur, *opacity)))]
    Shadow {
        color: UiColor,
        x: f32,
        y: f32,
        blur: f32,
        opacity: f32,
    },
    #[builder(Text, check = positive(*value))]
    LineHeight(f32),
    #[builder(Text)]
    Ellipsis(bool),
    HoverBackground(UiColor),
    PressedBackground(UiColor),
    #[builder(Button)]
    #[apply(Button = b.aria_expanded(*value))]
    Expanded(bool),
    #[builder(Layout, Button)]
    Tooltip(String),
    #[builder(Button)]
    ToggleState(bool),
    #[builder(Button, Scroll)]
    AriaLabel(String),
    #[builder(check = length(*value))]
    WidthPercent(f32),
    #[builder(check = length(*value))]
    HeightPercent(f32),
    #[builder(check = length(*width) && length(*height))]
    Size {
        width: f32,
        height: f32,
    },
    SizeFull,
    AbsoluteFill,
    FlexWidth,
    FlexHeight,
    #[builder(check = length(*value))]
    MinWidth(f32),
    #[builder(check = length(*value))]
    MinHeight(f32),
    #[builder(check = length(*value))]
    MaxWidth(f32),
    #[builder(check = length(*value))]
    MaxHeight(f32),
    #[builder(check = positive(*value))]
    AspectRatio(f32),
    BoxSizing(UiBoxSizing),
    #[builder(check = length(*value))]
    PaddingY(f32),
    #[builder(check = length(*value))]
    PaddingTop(f32),
    #[builder(check = length(*value))]
    PaddingBottom(f32),
    #[builder(check = length(*value))]
    PaddingLeft(f32),
    #[builder(check = length(*value))]
    PaddingRight(f32),
    #[builder(check = value.is_finite())]
    Margin(f32),
    #[builder(check = value.is_finite())]
    MarginX(f32),
    #[builder(check = value.is_finite())]
    MarginY(f32),
    #[builder(check = value.is_finite())]
    MarginLeft(f32),
    #[builder(check = value.is_finite())]
    MarginRight(f32),
    #[builder(check = value.is_finite())]
    MarginTop(f32),
    #[builder(check = value.is_finite())]
    MarginBottom(f32),
    #[builder(check = length(*value))]
    Capsule(f32),
    #[builder(check = length(*value))]
    Circle(f32),
    Center,
    #[builder(check = unit(*value))]
    CornerSmoothing(f32),
    Position(UiPosition),
    #[builder(check = x.is_finite() && y.is_finite())]
    Absolute {
        x: f32,
        y: f32,
    },
    #[builder(check = right.is_finite() && top.is_finite())]
    AbsoluteRight {
        right: f32,
        top: f32,
    },
    #[builder(check = right.is_finite() && bottom.is_finite())]
    AbsoluteBottomRight {
        right: f32,
        bottom: f32,
    },
    Selected(bool),
    Clip(bool),
    Material(UiGlass),
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Toggle)]
    Direction(UiDirection),
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Text, check = unit(*value))]
    Opacity(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Text)]
    Wrap(bool),
    #[builder(Layout, Button, Box)]
    Cursor(UiCursor),
    #[builder(Layout, check = *column_index != 0 && *row_index != 0)]
    GridCell {
        column_index: i16,
        row_index: i16,
    },
    #[builder(Layout, check = *column_index != 0 && *row_index != 0 && *columns > 0 && *rows > 0)]
    GridCellSpan {
        column_index: i16,
        row_index: i16,
        columns: u16,
        rows: u16,
    },
    #[builder(Layout, check = *value > 0)]
    ColumnSpan(u16),
    #[builder(Layout)]
    GridArea(String),
    #[builder(Layout)]
    Reverse(bool),
    #[builder(Layout, check = length(*value))]
    FlexBasis(f32),
    #[builder(Layout)]
    AlignSelf(UiAlign),
    #[builder(Layout, check = x.is_finite() && y.is_finite())]
    Translate {
        x: f32,
        y: f32,
    },
    #[builder(Layout, check = length(*value))]
    Scale(f32),
    #[builder(Layout, check = length(*value))]
    Blur(f32),
    #[builder(Layout)]
    SnapAlign(UiAlign),
    #[builder(Layout, check = length(*value))]
    StickyHeader(f32),
    #[builder(Layout)]
    MatchedGeometry(String),
    #[builder(Layout)]
    Group(String),
    #[builder(Layout)]
    AriaListItem,
    #[builder(Layout)]
    AriaAlert(String),
    #[builder(Layout)]
    AriaLog(String),
    #[builder(Layout, Text)]
    Selectable(bool),
    #[builder(Layout, Button, check = value.valid())]
    AnimateStyle(UiAnimation),
    #[builder(Layout, Button)]
    TrackHover,
    #[builder(Layout, Box, check = value.valid())]
    AnimateLayout(UiAnimation),
    #[builder(Grid, check = valid_tracks(value))]
    GridColumns(Vec<UiTrack>),
    #[builder(Grid, check = valid_tracks(value))]
    GridRows(Vec<UiTrack>),
    #[builder(Grid, check = valid_tracks(value))]
    GridAutoRows(Vec<UiTrack>),
    #[builder(Grid, check = valid_tracks(value))]
    GridAutoColumns(Vec<UiTrack>),
    #[builder(Grid)]
    GridFlow(UiGridFlow),
    #[builder(Grid, check = length(*value))]
    ColumnGap(f32),
    #[builder(Grid, check = length(*value))]
    RowGap(f32),
    #[builder(Scroll)]
    Axis(UiAxis),
    #[builder(Scroll)]
    BothAxes,
    #[builder(Scroll, check = value.is_finite())]
    ScrollTo(f32),
    #[builder(Scroll, check = value.is_finite())]
    ScrollBy(f32),
    #[builder(Scroll)]
    Snap(UiSnap),
    #[builder(Scroll)]
    FitContent,
    #[builder(Scroll)]
    FitCrossAxis,
    #[builder(Scroll, check = positive(*aspect_ratio) && positive(*zoom) && unit(*cross_position))]
    ZoomedContent {
        aspect_ratio: f32,
        zoom: f32,
        cross_position: f32,
    },
    #[builder(Button, check = value.is_finite())]
    FocusRingOffset(f32),
    #[builder(Button)]
    FocusRingColor(UiColor),
    #[builder(Button)]
    KeepFocus,
    #[builder(Button)]
    KeepPointerFocus,
    #[builder(Button)]
    TooltipImmediate(String),
    #[builder(Button)]
    SecondaryClicks,
    #[builder(Button)]
    TrackPress,
    #[builder(Text)]
    FontFamily(String),
    #[builder(Text)]
    BreakAll(bool),
    #[builder(Text)]
    TabularNums(bool),
    #[builder(Text, check = (1..=6).contains(value))]
    AriaHeading(u8),
    #[builder(Text)]
    Status,
    #[builder(Text)]
    SemanticHidden,
    #[builder(Text)]
    TextAlign(UiAlign),
    #[builder(Toggle)]
    ReadOnly(bool),
    #[builder(Toggle)]
    IndicatorOnly,
    #[builder(Layout, Button)]
    #[apply(all = b.track_hover())]
    OnHover {
        entered: String,
        left: String,
    },
    #[builder(Button)]
    #[apply(Button = b.track_press())]
    OnPress {
        down: String,
        up: String,
    },
    #[builder(Button, Input)]
    #[apply(Button = b.track_focus(), Input = b.rebuild_on_focus(true))]
    OnFocus {
        gained: String,
        lost: String,
    },
    #[builder(Button)]
    #[apply(Button = b.secondary_clicks())]
    OnSecondaryClick(String),
    #[builder(Button)]
    #[apply(Button = b)]
    OnActivate(crate::host::UiCommand),
    #[builder(Scroll)]
    #[apply(Scroll = b.track_offset())]
    OnScroll(String),
    #[builder(Layout, check = x.is_finite() && y.is_finite() && length(*scale) && motion.valid())]
    #[apply(Layout = b)]
    LivePose {
        x: f32,
        y: f32,
        scale: f32,
        motion: UiAnimation,
    },
    #[builder(Layout, check = unit(*alpha) && motion.valid())]
    #[apply(Layout = b)]
    LiveOpacity {
        alpha: f32,
        motion: UiAnimation,
    },
    #[builder(check = value.all(length))]
    PaddingEdges(UiEdges),
    Elevation(UiElevation),
    #[builder(Scroll, check = start.is_finite() && end.is_finite() && start <= end)]
    #[apply(Scroll = b.reveal_range(Some((*start, *end))))]
    RevealRange {
        start: f32,
        end: f32,
    },
    #[builder(Scroll, check = *extent > 0. && ((*index as f32 + 1.) * extent).is_finite())]
    #[apply(Scroll = b.reveal_item(Some(*index as usize), *extent))]
    RevealItem {
        index: u32,
        extent: f32,
    },
    #[builder(Grid, check = template(columns, rows, areas).valid())]
    #[apply(Grid = b.grid_template(template(columns, rows, areas)).expect("validated grid template"))]
    GridTemplate {
        columns: Vec<UiTrack>,
        rows: Vec<UiTrack>,
        areas: Vec<String>,
    },
    #[builder(Input)]
    Placeholder(String),
    #[builder(Input)]
    Multiline(bool),
    #[builder(Input)]
    ImeEnabled(bool),
    #[builder(Input)]
    Autofocus(bool),
    #[builder(Input, Button)]
    #[apply(Button = b)]
    RequestFocus(bool),
    #[builder(Layout, Button, Text)]
    #[apply(all = b)]
    RevealInScroll(bool),
    #[builder(Layout, Button, Text)]
    #[apply(all = b)]
    OnLayout(String),
    #[builder(Layout, check = unit(*amount) && margin.all(f32::is_finite))]
    #[apply(all = b)]
    OnInView {
        amount: f32,
        margin: UiEdges,
        entered: String,
        left: String,
    },
    #[builder(Layout)]
    #[apply(all = b)]
    OnHoverWithin {
        entered: String,
        left: String,
    },
    #[builder(Input)]
    Search(bool),
    #[builder(Input)]
    Borderless,
    #[builder(Input)]
    ValidationError(String),
    #[builder(Input)]
    #[apply(Input = b)]
    OnSubmit(String),
    #[builder(Input, Layout)]
    #[apply(Input = b.navigation(true), Layout = b)]
    OnNavigation(String),
    #[builder(Text)]
    #[apply(Text = b)]
    Spans(Vec<UiTextSpan>),
    #[builder(Text)]
    #[apply(Text = b)]
    Highlights(Vec<UiHighlight>),
    #[builder(Text)]
    #[apply(Text = b)]
    InlineLinks(Vec<UiLink>),
    #[builder(Layout)]
    #[apply(Layout = b.track_hover())]
    OnPointer(String),
    #[builder(Layout, check = plico::PinnedRect::new(rest.native(), shown.native()).is_some())]
    #[apply(Layout = b.pinned_rect(plico::PinnedRect::new(rest.native(), shown.native()).expect("validated pinned rectangle")))]
    PinnedRect {
        rest: UiRect,
        shown: UiRect,
    },
    #[builder(Button, check = bounds.bounds().is_finite() && bounds.width > 0. && bounds.height > 0.)]
    #[apply(Button = b.custom_tooltip(message.as_str(), bounds.bounds()))]
    CustomTooltip {
        message: String,
        bounds: UiRect,
    },
    #[builder(Button)]
    TrackFocus,
    #[builder(Button)]
    AriaExpanded(bool),
    #[builder(Scroll)]
    #[apply(Scroll = b.track_pull_to_refresh())]
    OnPullToRefresh(String),
    #[builder(Scroll)]
    #[apply(Scroll = b.track_offset())]
    OnViewport(String),
    #[builder(check = value.all(f32::is_finite))]
    AbsoluteInsets(UiEdges),
}

#[cfg(feature = "compiler")]
fn property_method(
    out: &mut String,
    builder: &str,
    method: &str,
    variant: &str,
    fields: &[(&str, String)],
    payload: &str,
) {
    use std::fmt::Write;
    write!(out, "    pub fn {method}(self").unwrap();
    for (name, ty) in fields {
        write!(out, ", {name}: {ty}").unwrap();
    }
    writeln!(
        out,
        ") -> {builder} {{ return {builder} {{ spec: with_property(self.spec, UiProperty::{variant}{payload}) }}; }}"
    )
    .unwrap();
}

#[cfg(feature = "compiler")]
pub(crate) fn identifiers<'a>(
    sources: impl IntoIterator<Item = &'a str>,
) -> impl Fn(&str) -> bool + 'a {
    // Keep all overloads for every identifier that occurs in the source. False
    // positives (comments and strings) are safe. Inspect trims the verified IR.
    let mut names = std::collections::HashSet::new();
    let mut complete = true;
    for src in sources {
        complete = false;
        names.extend(src.split(|c: char| !c.is_ascii_alphanumeric() && c != '_'));
    }
    move |method: &str| complete || names.contains(method)
}

#[cfg(feature = "compiler")]
pub(crate) fn ui_api<'a>(sources: impl IntoIterator<Item = &'a str>) -> String {
    let mut out = String::new();
    emit_builders(identifiers(sources), |_, part| out.push_str(&part));
    out
}

#[cfg(feature = "compiler")]
pub(crate) fn emit_builders(used: impl Fn(&str) -> bool, mut emit: impl FnMut(&str, String)) {
    use std::fmt::Write;
    emit("ui", include_str!("../ui.tyl").into());
    for (kind, name) in [
        (Builder::Layout, "LayoutBuilder"),
        (Builder::Grid, "GridBuilder"),
        (Builder::Scroll, "ScrollBuilder"),
        (Builder::Text, "TextBuilder"),
        (Builder::Button, "ButtonBuilder"),
        (Builder::Box, "BoxBuilder"),
        (Builder::Toggle, "ToggleBuilder"),
        (Builder::Input, "InputBuilder"),
    ] {
        let mut out = String::new();
        writeln!(
            out,
            "pub struct {name} {{ spec: UiBuilder }}\nimpl {name} {{"
        )
        .unwrap();
        // The optional input registration supplies its own constructor and show.
        if kind != Builder::Input {
            let container = matches!(kind, Builder::Layout | Builder::Grid | Builder::Scroll);
            let mount = if container { "begin" } else { "show" };
            writeln!(
                out,
                "    pub fn {mount}(self) -> void {{ __plico_declare(self.spec, {container}); }}"
            )
            .unwrap();
            if kind == Builder::Button {
                out.push_str(
                    "    pub fn begin(self) -> void { __plico_declare(self.spec, true); }\n",
                );
            }
        }
        UiProperty::methods(kind, name, &mut out, &used);
        out.push_str("}\n");
        emit(name, out);
    }
}

fn shadow(color: UiColor, x: f32, y: f32, blur: f32, opacity: f32) -> plico::Elevation {
    plico::Elevation::contact(plico::BoxShadow::new([x, y], blur, opacity).color(color.into()))
}

pub(super) fn template(
    columns: &[UiTrack],
    rows: &[UiTrack],
    areas: &[String],
) -> plico::GridTemplate {
    plico::GridTemplate {
        columns: columns.iter().map(UiTrack::native).collect(),
        rows: rows.iter().map(UiTrack::native).collect(),
        areas: areas.to_vec(),
        ..Default::default()
    }
}
