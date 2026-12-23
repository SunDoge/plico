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

#[derive(Tyle, plico_macros::TyleProperties)]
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
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Toggle)]
    Gap(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Padding(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Toggle)]
    Width(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Toggle)]
    Height(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    WidthFull,
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    HeightFull,
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Radius(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Text)]
    Grow(f32),
    #[builder(Layout, Text, Button, Input, Toggle)]
    FontSize(f32),
    #[builder(Text, Button)]
    Weight(u16),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Background(UiColor),
    #[builder(Layout, Text, Button, Input, name = "color")]
    #[apply(Layout = b.text_color(value.native()), Button = b.text_color(value.native()))]
    Foreground(UiColor),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Align(UiAlign),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Justify(UiJustify),
    #[builder(Button)]
    Primary,
    #[builder(Button)]
    Ghost,
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Toggle)]
    Disabled(bool),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Shrink(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    PaddingX(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Border { width: f32, color: UiColor },
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    #[apply(all = b.elevation(shadow(*color, *x, *y, *blur, *opacity)))]
    Shadow {
        color: UiColor,
        x: f32,
        y: f32,
        blur: f32,
        opacity: f32,
    },
    #[builder(Text)]
    LineHeight(f32),
    #[builder(Text)]
    Ellipsis(bool),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    HoverBackground(UiColor),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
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
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    WidthPercent(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    HeightPercent(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Size { width: f32, height: f32 },
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    SizeFull,
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    MinWidth(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    MinHeight(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    MaxWidth(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    MaxHeight(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    AspectRatio(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    BoxSizing(UiBoxSizing),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    PaddingY(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    PaddingTop(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    PaddingBottom(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    PaddingLeft(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    PaddingRight(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Margin(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    MarginX(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    MarginY(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    MarginLeft(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    MarginRight(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    MarginTop(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    MarginBottom(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Capsule(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Circle(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Center,
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    CornerSmoothing(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Position(UiPosition),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Absolute { x: f32, y: f32 },
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    AbsoluteRight { right: f32, top: f32 },
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    AbsoluteBottomRight { right: f32, bottom: f32 },
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Selected(bool),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Clip(bool),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Material(UiGlass),
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Toggle)]
    Direction(UiDirection),
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Text)]
    Opacity(f32),
    #[builder(Layout, Scroll, Grid, Button, Box, Input, Text)]
    Wrap(bool),
    #[builder(Layout, Button, Box)]
    Cursor(UiCursor),
    #[builder(Layout)]
    GridCell { column_index: i16, row_index: i16 },
    #[builder(Layout)]
    GridCellSpan {
        column_index: i16,
        row_index: i16,
        columns: u16,
        rows: u16,
    },
    #[builder(Layout)]
    ColumnSpan(u16),
    #[builder(Layout)]
    GridArea(String),
    #[builder(Layout)]
    Reverse(bool),
    #[builder(Layout)]
    FlexBasis(f32),
    #[builder(Layout)]
    AlignSelf(UiAlign),
    #[builder(Layout)]
    Translate { x: f32, y: f32 },
    #[builder(Layout)]
    Scale(f32),
    #[builder(Layout)]
    Blur(f32),
    #[builder(Layout)]
    SnapAlign(UiAlign),
    #[builder(Layout)]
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
    #[builder(Layout, Button)]
    AnimateStyle(UiAnimation),
    #[builder(Layout, Button)]
    TrackHover,
    #[builder(Layout, Box)]
    AnimateLayout(UiAnimation),
    #[builder(Grid)]
    GridColumns(Vec<UiTrack>),
    #[builder(Grid)]
    GridRows(Vec<UiTrack>),
    #[builder(Grid)]
    GridAutoRows(Vec<UiTrack>),
    #[builder(Grid)]
    GridAutoColumns(Vec<UiTrack>),
    #[builder(Grid)]
    GridFlow(UiGridFlow),
    #[builder(Grid)]
    ColumnGap(f32),
    #[builder(Grid)]
    RowGap(f32),
    #[builder(Scroll)]
    Axis(UiAxis),
    #[builder(Scroll)]
    BothAxes,
    #[builder(Scroll)]
    ScrollTo(f32),
    #[builder(Scroll)]
    ScrollBy(f32),
    #[builder(Scroll)]
    Snap(UiSnap),
    #[builder(Scroll)]
    FitContent,
    #[builder(Scroll)]
    FitCrossAxis,
    #[builder(Scroll)]
    ZoomedContent {
        aspect_ratio: f32,
        zoom: f32,
        cross_position: f32,
    },
    #[builder(Button)]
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
    #[builder(Text)]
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
    OnHover { entered: String, left: String },
    #[builder(Button)]
    #[apply(Button = b.track_press())]
    OnPress { down: String, up: String },
    #[builder(Button, Input)]
    #[apply(Button = b.track_focus(), Input = b.rebuild_on_focus(true))]
    OnFocus { gained: String, lost: String },
    #[builder(Button)]
    #[apply(Button = b.secondary_clicks())]
    OnSecondaryClick(String),
    #[builder(Button)]
    #[apply(Button = b)]
    OnActivate(crate::host::UiCommand),
    #[builder(Scroll)]
    #[apply(Scroll = b.track_offset())]
    OnScroll(String),
    #[builder(Layout)]
    #[apply(Layout = b)]
    LivePose {
        x: f32,
        y: f32,
        scale: f32,
        motion: UiAnimation,
    },
    #[builder(Layout)]
    #[apply(Layout = b)]
    LiveOpacity { alpha: f32, motion: UiAnimation },
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    PaddingEdges(UiEdges),
    #[builder(Layout, Scroll, Grid, Button, Box, Input)]
    Elevation(UiElevation),
    #[builder(Scroll)]
    #[apply(Scroll = b.reveal_range(Some((*start, *end))))]
    RevealRange { start: f32, end: f32 },
    #[builder(Scroll)]
    #[apply(Scroll = b.reveal_item(Some(*index as usize), *extent))]
    RevealItem { index: u32, extent: f32 },
    #[builder(Grid)]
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
    #[builder(Layout)]
    #[apply(all = b)]
    OnInView {
        amount: f32,
        margin: UiEdges,
        entered: String,
        left: String,
    },
    #[builder(Layout)]
    #[apply(all = b)]
    OnHoverWithin { entered: String, left: String },
    #[builder(Input)]
    Search(bool),
    #[builder(Input)]
    Borderless,
    #[builder(Input)]
    PaddingZero,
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
    #[builder(Layout)]
    #[apply(Layout = b.pinned_rect(plico::PinnedRect::new(rest.native(), shown.native()).expect("validated pinned rectangle")))]
    PinnedRect { rest: UiRect, shown: UiRect },
    #[builder(Button)]
    #[apply(Button = b.custom_tooltip(message.as_str(), bounds.bounds()))]
    CustomTooltip { message: String, bounds: UiRect },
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
    plico::Elevation {
        contact: Some(plico::BoxShadow {
            color: color.into(),
            offset_x: x,
            offset_y: y,
            blur,
            spread: 0.,
            opacity,
        }),
        ambient: None,
    }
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
