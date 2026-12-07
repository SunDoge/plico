//! Context-first widget constructors. Ordinary functions compose application widgets.
//!
//! Builders borrow the context, apply configuration, then submit when consumed or
//! dropped. No `.show(cx)` or widget trait implementation is needed.
//!
//! ```
//! use plico::{Engine, prelude::*};
//! #[component]
//! #[rustfmt::skip]
//! fn settings(cx: &mut UiContext) {
//!     column(cx).gap(12) + |cx| {
//!         text(cx, "Settings").font_size(24);
//!         button(cx).text("Save").primary();
//!     };
//! }
//! Engine::default().frame_declarations(settings).unwrap();
//! ```
use crate::{SvgAsset, UiContext};
use std::borrow::Cow;

pub mod command;
mod layout;
pub mod mobile;
pub use layout::{divider, scroll, scroll_both, scroll_horizontal, spacer};

mod cloth;
pub use cloth::{ClothMotion, ClothRender, ClothSurface, cloth_surface};
mod transitions;
pub use transitions::{
    SlideEdge, SwitchTransition, animated_switch, animated_switch_with, sliding_pane,
    sliding_pane_with,
};

/// Declare a vertical container; consume it with `+ |cx| { ... }` or `.children(...)`.
pub fn column<'u, 'e>(cx: &'u mut crate::UiContext<'e>) -> crate::Layout<'u, 'e> {
    cx.column()
}
/// Place a window-owned browser view in the content box of a layout.
pub fn web_view<'u, 'e>(
    cx: &'u mut crate::UiContext<'e>,
    view: crate::EmbeddedViewKey,
) -> crate::Layout<'u, 'e> {
    column(cx).embed_native_view(view)
}

/// Declare a grid container.
pub fn grid<'u, 'e>(cx: &'u mut crate::UiContext<'e>) -> crate::Layout<'u, 'e> {
    cx.grid()
}
/// Declare a horizontal container.
pub fn row<'u, 'e>(cx: &'u mut crate::UiContext<'e>) -> crate::Layout<'u, 'e> {
    cx.row()
}
/// Declare text; borrowed strings remain borrowed during the declaration.
pub fn text<'u, 'e, 't>(
    cx: &'u mut crate::UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
) -> crate::Text<'u, 'e, 't> {
    cx.text(label)
}
/// Declare a themed button, then configure it before reading its response.
pub fn button<'u, 'e, 't>(cx: &'u mut crate::UiContext<'e>) -> crate::Button<'u, 'e, 't> {
    cx.themed_button()
}
/// Declare button behavior without appearance; the label names it for accessibility.
pub fn button_base<'u, 'e, 't>(
    cx: &'u mut crate::UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
) -> crate::ButtonBase<'u, 'e, 't> {
    cx.button_base(label)
}
/// Declare a compile-time embedded SVG asset.
pub fn svg<'u, 'e>(cx: &'u mut crate::UiContext<'e>, asset: &SvgAsset) -> crate::Svg<'u, 'e> {
    cx.svg(asset)
}
/// Declare generated SVG markup (for example a cached data visualization).
pub fn svg_source<'u, 'e>(cx: &'u mut crate::UiContext<'e>, source: String) -> crate::Svg<'u, 'e> {
    cx.svg_source(source)
}
/// Declare an embedded raster image; the backend decodes and caches it.
pub fn image<'u, 'e>(
    cx: &'u mut crate::UiContext<'e>,
    asset: &'u crate::ImageAsset,
) -> crate::Image<'u, 'e> {
    cx.image(asset)
}
/// Declare decoded RGBA pixels with the same placement and accessibility as an image asset.
pub fn bitmap<'u, 'e>(
    cx: &'u mut crate::UiContext<'e>,
    frame: &crate::Bitmap,
) -> crate::Image<'u, 'e> {
    let mut image = cx.image_leaf(None);
    image.bitmap = Some(frame.clone());
    image
}
/// Declare and configure a controlled switch. Dropping it submits the declaration.
pub fn switch<'u, 'e, 't>(
    cx: &'u mut crate::UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    value: &'t mut bool,
) -> crate::Toggle<'u, 'e, 't> {
    cx.toggle_control(crate::Kind::Switch, label, value, true)
}

/// A switch with controlled state and accessibility, ready for custom children.
pub fn switch_base<'u, 'e, 't>(
    cx: &'u mut crate::UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    value: &'t mut bool,
) -> crate::Toggle<'u, 'e, 't> {
    cx.toggle_control(crate::Kind::Switch, label, value, false)
}
/// Declare and configure a controlled checkbox; `.changed()` reads its response.
pub fn checkbox<'u, 'e, 't>(
    cx: &'u mut crate::UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    value: &'t mut bool,
) -> crate::Toggle<'u, 'e, 't> {
    cx.toggle_control(crate::Kind::Checkbox, label, value, true)
}

/// A checkbox with controlled state and accessibility, ready for custom children.
pub fn checkbox_base<'u, 'e, 't>(
    cx: &'u mut crate::UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    value: &'t mut bool,
) -> crate::Toggle<'u, 'e, 't> {
    cx.toggle_control(crate::Kind::Checkbox, label, value, false)
}

/// Format text synchronously without allocating a fresh temporary String each frame.
pub fn text_fmt<'u, 'e>(
    cx: &'u mut crate::UiContext<'e>,
    args: std::fmt::Arguments<'_>,
) -> crate::Text<'u, 'e, 'static> {
    cx.text_fmt(args)
}

/// An SVG alpha mask in the inherited text color, one em high by default.
pub fn icon<'u, 'e>(cx: &'u mut crate::UiContext<'e>, asset: &SvgAsset) -> crate::Svg<'u, 'e> {
    cx.svg(asset).into_icon()
}

mod alert;
mod avatar;
mod calendar;
mod checkbox;
mod collection;
pub use collection::{PrefixSearch, RowSpan, choose_key};
mod colorpicker;
mod combobox;
mod composite;
mod dateinput;
mod decimalinput;
mod desktop;
mod net_image;
mod toast;
pub use toast::{
    Toast, ToastEvent, ToastHost, ToastKind, ToastTiming, toast_viewport, toast_viewport_base,
};
mod disclosure;
mod editabletext;
mod field_mark;
mod find;
mod form;
mod gridview;
mod indicators;
mod media;
mod menubutton;
mod navigation;
mod numberinput;
mod numeric_text;
pub use numeric_text::{numeric_text, numeric_text_with};
mod outline;
mod search;
mod segmented;
mod sidebar;
mod split;
mod splitbutton;
pub use menubutton::{MenuButton, menu_button};
mod table;
mod timeinput;
mod togglebutton;
mod tokenfield;
mod toolbar;
mod tree;
pub use alert::{ALERT_DISMISSED, alert_dialog};
pub use avatar::{Avatar, avatar};
pub use calendar::{CalendarResponse, calendar, calendar_browse, calendar_content, calendar_with};
pub use checkbox::{
    CheckboxGroupItem, checkbox_group, checkbox_indicator, checkbox_state, checkbox_state_base,
};
pub use colorpicker::{color_picker, color_well};
pub use combobox::{
    ComboboxBase, ComboboxResult, SuggestionFieldOptions, SuggestionResponse, autocomplete,
    autocomplete_with, combobox, combobox_base, combobox_with,
};
pub use composite::{
    NavEntryAppearance, Panel, ProgressOptions, badge, badge_colored, choice, nav_entry,
    nav_entry_with_appearance, nav_item, nav_menu, panel, progress, progress_bar, progress_with,
    separator, stat,
};
pub use dateinput::{date_input, date_input_with, date_picker_button};
pub use decimalinput::decimal_input;
pub use desktop::{
    Tab, TabList, Tabs, drag_area, drag_area_content, tabs, tabs_base, toolbar, toolbar_spacer,
};
pub use disclosure::{
    accordion, accordion_base, accordion_item, accordion_item_with_response, collapsible,
    collapsible_base, collapsible_with_response,
};
pub use editabletext::{EditableText, EditableTextResponse, editable_text};
pub use find::{FindResponse, find_bar};
pub(crate) use form::FormColumns;
pub use form::{Field, Fieldset, field, fieldset, fieldset_group, form};
pub use gridview::{GridReorder, GridView, GridViewResponse, grid_view};
pub use indicators::{
    MeterLevels, MeterOptions, meter, meter_with, progress_ring, progress_ring_sized, rating,
    rating_labeled, spinner, spinner_sized, spinner_with, stepper, stepper_labeled,
};
pub use media::{RubyText, ruby_text};
pub use navigation::{
    back_button, breadcrumbs, breadcrumbs_named, forward_button, link, link_base, link_url,
    route_link,
};
pub use net_image::{
    IMAGE_FADE_DURATION, NetImageOptions, NetImageSource, image_fade_opacity, net_image,
};
pub use numberinput::number_input;
pub use outline::{
    Outline, OutlineResponse, OutlineRow, OutlineState, OutlineTable, OutlineTableResponse,
    OutlineTableState, outline, outline_table,
};
pub use search::{SearchField, SearchResponse, search_box, search_field};
pub use segmented::{
    Segment, Segmented, SegmentedTrack, Segments, segmented, segmented_base, segmented_control,
};
pub use sidebar::{
    sidebar, sidebar_choice, sidebar_choice_with, sidebar_entry, sidebar_item, sidebar_section,
};
#[doc(hidden)]
pub use split::{SplitAxis, SplitGeometry};
pub use split::{
    SplitLimits, SplitPane, split, split_pane, split_percent, split_vertical,
    split_vertical_percent,
};
pub use splitbutton::{
    NativeSplitButtonResponse, SplitButton, SplitButtonResponse, native_split_button,
    primary_split_button, split_button,
};
pub use table::{
    Table, TableCellCommand, TableCellRange, TableCellsStyle, TableColumnSpec, TableHeaderCommand,
    TableLayout, TableReorder, TableResponse, TableSort, TableState, table,
};
pub use timeinput::time_input;
pub use togglebutton::{
    ToggleButton, ToggleButtonResponse, ToggleGroup, toggle_base, toggle_button, toggle_group,
};
pub use tokenfield::{TokenField, TokenFieldResponse, token_field};
pub(crate) use toolbar::toolbar_overflow;
pub use tree::{
    TreeItemBase, TreeItemState, tree, tree_base, tree_disclosure, tree_item, tree_item_base,
};

/// A native editor. `TextBuffer::multiline()` enables wrapped, top-aligned text;
/// ordinary and secret buffers remain single-line.
pub fn text_input<'u, 'e, 't>(
    cx: &'u mut crate::UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    buffer: &crate::TextBuffer,
) -> crate::Input<'u, 'e, 't> {
    cx.text_input(label, buffer)
}

/// Edit an ordinary string with persistent caret, selection, and IME state.
/// Use [`text_input`] with a secret [`crate::TextBuffer`] for credentials.
#[track_caller]
pub fn text_input_string<'u, 'e, 't>(
    cx: &'u mut crate::UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    value: &'t mut String,
) -> crate::Input<'u, 'e, 't> {
    cx.text_input_string(label, value)
}

/// Edit a string on a single line, with native selection, focus and IME.
#[track_caller]
pub fn text_input_base<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    value: &'t mut String,
) -> crate::Input<'u, 'e, 't> {
    cx.bound_text_input(label, value, false, false)
}

/// Edit a multiline string in a themed text area.
#[track_caller]
pub fn text_area<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    value: &'t mut String,
) -> crate::Input<'u, 'e, 't> {
    cx.bound_text_input(label, value, true, true)
}

/// Edit a multiline string with application-owned appearance.
#[track_caller]
pub fn text_area_base<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    value: &'t mut String,
) -> crate::Input<'u, 'e, 't> {
    cx.bound_text_input(label, value, true, false)
}

/// A window-level modal portal. Its content closure executes immediately.
pub fn modal<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    state: &'s mut crate::ModalState,
) -> crate::Modal<'u, 'e, 's> {
    cx.modal(state)
}

/// Center an application-styled panel and backdrop with modal input isolation.
pub fn dialog_base<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    state: &'s mut crate::ModalState,
) -> crate::ModalBase<'u, 'e, 's> {
    cx.modal(state).bare()
}

/// Show an application-styled panel beside a separate anchor. An outside
/// press dismisses it and continues to the control beneath the pointer.
pub fn popover_base<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    anchor: crate::PopoverAnchor,
    state: &'s mut crate::PopoverState,
) -> crate::ModalBase<'u, 'e, 's> {
    cx.modal(state).title("").bare_anchored(anchor, true)
}

pub fn shader<'u, 'e>(
    cx: &'u mut UiContext<'e>,
    asset: &crate::ShaderAsset,
) -> crate::Shader<'u, 'e, 'static> {
    cx.shader(asset)
}

pub fn slider<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    value: &'t mut f64,
    range: std::ops::RangeInclusive<f64>,
) -> crate::Slider<'u, 'e, 't> {
    cx.slider(label, value, range)
}

/// A slider with discrete values and visible ticks for grids of up to 61 positions.
pub fn step_slider<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    value: &'t mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
) -> crate::Slider<'u, 'e, 't> {
    let metrics = cx.theme().metrics;
    cx.slider(label, value, range)
        .step(step)
        .with_step_geometry(metrics)
}

/// A slider for a custom face. Pointer input spans its padded content box.
pub fn slider_base<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    value: &'t mut f64,
    range: std::ops::RangeInclusive<f64>,
) -> crate::Slider<'u, 'e, 't> {
    cx.slider_base(label, value, range)
}

/// A two-thumb slider with the active fill between the ends. Each thumb
/// has its own keyboard focus and accessible numeric value.
pub fn range_slider<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<Cow<'t, str>>,
    low: &'t mut f64,
    high: &'t mut f64,
    range: std::ops::RangeInclusive<f64>,
) -> crate::Slider<'u, 'e, 't> {
    cx.range_slider(label, low, high, range)
}

/// Declare a trigger and a portable anchored popup.
pub fn popover<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    state: &'s mut crate::PopoverState,
    label: impl Into<Cow<'s, str>>,
) -> crate::Popover<'u, 'e, 's> {
    cx.popover(state, label)
}

mod menu_columns;
pub(crate) use menu_columns::MenuColumns;
mod popup;
mod submenu;
pub use submenu::{menu_panel_style, submenu};
mod radio;
pub use popup::{
    ContextMenuState, MenuBase, MenuItem, MenuItemContent, Select, SelectBase, SelectOption,
    SelectResponse, context_menu_base, menu, menu_base, menu_group, menu_item, select, select_base,
    submenu_base,
};
pub use radio::{radio, radio_base, radio_group, radio_group_layout};

mod tooltip;
pub use tooltip::{InstantTooltip, Tooltip, tooltip, tooltip_base};

/// Fixed-height virtual scrolling list. Only visible rows and overscan are declared.
pub fn virtual_list<'u, 'e>(
    cx: &'u mut crate::UiContext<'e>,
    count: usize,
    row_height: f32,
) -> crate::VirtualList<'u, 'e> {
    crate::VirtualList::new(cx, count, row_height)
}

/// Variable-height virtual scrolling list. Visible rows are measured by the
/// host; unseen rows use the running measured average.
pub fn variable_virtual_list<'u, 'e>(
    cx: &'u mut crate::UiContext<'e>,
    count: usize,
    estimated_row_height: f32,
) -> crate::VariableVirtualList<'u, 'e> {
    crate::VariableVirtualList::new(cx, count, estimated_row_height)
}

mod inspection;
pub(crate) mod inspector;
pub use inspection::{TableColumn, property_field, table_header, table_row};
pub use inspector::{InspectorState, inspector};

mod settings;
pub use settings::{SettingsRow, SettingsSection, settings_row, settings_section};

mod feedback;
pub use crate::Tone;
pub use feedback::{alert, badge_tone, chip, empty_state, notification, pagination, skeleton, tag};
pub mod liquid;
pub mod loading;
pub use loading::{LoadingKind, LoadingOptions, loading_indicator};
