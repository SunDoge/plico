//! Immediate API over a generational retained arena. Renderer-free foundation.
#![forbid(unsafe_code)]
extern crate self as plico;
mod accessibility;
mod arena;
mod asset;
mod bitmap;
pub use bitmap::{Bitmap, BitmapError};
pub mod chart;
mod clock;
mod context_menu;
mod cursor;
pub use cursor::CursorStyle;
pub mod drawing;
#[doc(hidden)]
pub use context_menu::ContextMenuInvocation;
#[doc(hidden)]
pub use context_menu::MenuKeyboardFocus;
pub use context_menu::{
    ContextMenuCommand, ContextMenuItem, ContextMenuSelection, MenuMark, MenuShortcut,
};
mod drag_drop;
mod native_drag;
#[doc(hidden)]
pub use drag_drop::DragValue;
pub use drag_drop::{DragResponse, DropResponse};
pub use native_drag::{
    DragImage, DropAction, DropData, DropFormat, NativeDragOffer, NativeDragOptions,
    NativeDragOutcome, NativeDragResponse, NativeDrop, NativeDropResponse,
};
#[doc(hidden)]
pub use native_drag::{DropAcceptance, NativeDragEvent, NativeDragPreview, NativeDragRequest};
mod engine;
mod gestures;
mod view_input;
pub use view_input::{ViewInput, ViewInputHandler};
#[doc(hidden)]
pub mod avatar_appearance;
#[doc(hidden)]
pub mod color_edit;
pub mod icons;
mod indicator;
mod inline_link;
#[doc(hidden)]
pub mod popup_attachment;
pub use gestures::GestureInput;
mod input;
mod picking;
mod scroll_state;
mod text_input_client;
pub use inline_link::{
    InlineLink, InlineLinkActivation, InlineLinkMenuBuilder, InlineLinkMenuSelection,
    InlineTooltipRequest, TooltipPreviewRequest,
};
#[doc(hidden)]
pub use text_input_client::TextInputBinding;
pub use text_input_client::{
    ImeRangeResult, TextClientEdit, TextInputCharacterRect, TextInputClient, TextInputSnapshot,
    TextReplacement,
};
mod keyboard;
pub use keyboard::{
    KeyEvent, KeyLocation, KeyPhase, Modifiers, Shortcut, ShortcutConflict, ShortcutMap,
    StandardShortcut,
};
mod layout;
mod local;
mod rebuild;
pub use rebuild::RebuildHandle;
mod localization;
mod masonry;
mod memo;
pub use localization::{
    DayPeriods, DecimalValidation, Localizer, TextEditMenuLabels, TimeInputFormat, english,
};
pub use masonry::{MasonryLayout, MasonrySlot};
mod storage;
pub use calendar::{CalendarDate, CalendarMode, CalendarState, WeekStart};
pub use local::LocalState;
#[doc(hidden)]
pub use storage::{StateStorage, StorageKey};
pub use storage::{StateStorageSnapshot, StorageError};
mod calendar;
pub mod effects;
pub mod materials;
mod modal;
mod model;
mod motion;
mod timeline;
pub use materials::{BackdropBlur, Elevation, GlassStyle, LiquidGlass, ScrollEdgeSide};
mod router;
#[doc(hidden)]
pub use input::visual_word_boundary;
pub use input::{InputEdit, InputNavigation, InputPresentation, TextBuffer};
pub use layout::*;
pub use modal::{
    Modal, ModalBase, ModalResponse, ModalState, Popover, PopoverAnchor, PopoverState,
};
#[doc(hidden)]
pub use motion::OpticalSpring;
#[doc(hidden)]
pub use motion::ValueChannel;
pub use motion::{
    Animation, CarouselMotion, ContentTransition, ContentTransitionFrame, DragBounds, DragMotion,
    ListItemFrame, ListState, PinnedRect, SharedElementFrame, SharedElementGeometry,
    SharedElementMotion, SpringOptions, SpringPhysics, nearest_snap, nearest_snap_point,
};
pub use scroll_state::{ScrollAlign, ScrollIntoViewOptions, ScrollPosition, ScrollState};
#[doc(hidden)]
pub use scroll_state::{ScrollRequest, TrackedScrollMotion};
pub use timeline::{
    Keyframe, KeyframeOptions, KeyframePlayback, LoopPhase, Placement, Pulse, REPEAT_FOREVER,
    Timeline, TimelineOffset, TimelineOptions, TimelinePass, TimelinePlayhead, Tween,
    after_previous, at_label, at_time, with_previous,
};
mod visibility;
pub use visibility::VisibleRegion;
mod virtual_list;
#[doc(hidden)]
pub use virtual_list::VariableHeights;
#[doc(hidden)]
pub use virtual_list::row_snap::{RowSnapGeometry, SnapTargets};
pub use virtual_list::{VariableVirtualList, VirtualList, VirtualListResponse};
mod decimal;
pub use decimal::DecimalDraft;
mod numeric;
pub use numeric::{
    NumberFormat, NumericRange, NumericTextRange, SliderResponse, ValueControlResponse,
};
mod shader;
pub use shader::{ShaderAsset, ShaderBuiltin, ShaderParams, ShaderTransition, ShaderValue};
mod selection;
pub use plico_platform::document_link;
pub use plico_platform::effect::HapticFeedback;
#[doc(hidden)]
pub use plico_platform::embedded_view::EmbeddedViewKey;
pub use plico_platform::transfer;
pub use plico_platform::window_lifecycle::AppLifecycleEvent;
pub use selection::{ClipboardContent, SelectedText, SelectionCopyMode};
#[doc(hidden)]
pub use selection::{edge_scroll_speed, grapheme_floor, unit_range};
mod snapshot;
mod text_style;
mod time;
pub use time::TimeOfDay;
mod preferences;
pub use preferences::DisplayPreferences;
mod theme;
mod ui;
pub mod widgets;
pub use accessibility::{AccessibilityMetadata, AccessibilityRelations};
pub use arena::{Arena, Entity};
pub use asset::{ImageAsset, ImageFit, ImagePlacement, SvgAsset};
pub use clock::{Clock, ClockError, FrameTime, SystemClock, VirtualClock};
#[doc(hidden)]
pub use engine::CollectionEvent;
pub use engine::{DragContact, Engine};
#[doc(hidden)]
pub use engine::{TableCellInput, TableColumnInput};
pub use indicator::{MeterLevels, MeterOptions, ProgressOptions};
pub use model::{
    Align, BoxShadow, Changes, Color, CornerRadii, CubicBezier, Easing, FocusAxis, FontFamily,
    FrameDelta, FrameError, FrameStats, ImplicitKey, Justify, Key, Kind, LinearGradient, Motion,
    NodeChange, NodeRef, Presentation, Size, SliderSpec, SliderThumb, Snap, Style, StyleDiff,
    StyleProperties, TextSpan, WidgetRole,
};
#[doc(hidden)]
pub use model::{JoinedEdge, TableColumnControl};
#[doc(hidden)]
pub use plico_macros::legacy_component as component;
pub use plico_macros::{Route, text};
pub use router::{BackGesture, DEFAULT_HISTORY_LIMIT, Route, Router, RouterTransition, RouterView};
pub use snapshot::{PathKey, ViewNode};
pub use theme::{Metrics, Theme, Tone};
#[doc(hidden)]
pub use widgets::SplitAxis;
/// Semantic roles for a read-only table assembled from ordinary layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableRole {
    Table,
    Row,
    Cell,
    ColumnHeader,
}
pub use widgets::{SelectOption, SelectResponse};
/// A widget builds immediately. Its data and callbacks never enter the retained node arena.
pub trait Widget {
    type Response;
    fn show(self, ui: &mut UiContext<'_>) -> Self::Response;
}
impl<F, R> Widget for F
where
    F: FnOnce(&mut UiContext<'_>) -> R,
{
    type Response = R;
    fn show(self, ui: &mut UiContext<'_>) -> R {
        self(ui)
    }
}
pub use engine::View;
pub use ui::{
    Button, ButtonBase, CheckState, CheckboxIndicator, Image, InnerResponse, Input, InputResponse,
    Layout, NodeHandle, Response, Shader, Slider, Svg, Text, Toggle, ToggleResponse, UiContext,
};
/// Implementation surface that `plico-macros` generated code links against.
///
/// These are as public and stable as any other API: the macros compile into
/// downstream code that references these items by path. `site_id` and the
/// FNV-1a hasher back deterministic identity across builds; `bitflags` is
/// re-exported because generated invalidation flags need it in scope.
pub mod macro_support {
    /// Shared setter definitions used by framework builders and property editors.
    #[doc(hidden)]
    pub use crate::__plico_text_style_methods as text_style_methods;
    pub use bitflags::bitflags;
    /// Deterministic namespace hash, evaluated at compile time by macros.
    pub const fn site_id(namespace: &str, site: u32) -> u64 {
        let bytes = namespace.as_bytes();
        let mut hash = 0xcbf29ce484222325u64;
        let mut i = 0;
        while i < bytes.len() {
            hash = (hash ^ bytes[i] as u64).wrapping_mul(0x100000001b3);
            i += 1;
        }
        (hash ^ site as u64).wrapping_mul(0x100000001b3)
    }
    /// FNV-1a hasher for runtime scope identity. Unlike `DefaultHasher`, its
    /// output is stable across compiler versions, so declaration paths and
    /// persisted snapshots share identities with `site_id`.
    pub struct StableHasher(u64);
    impl Default for StableHasher {
        fn default() -> Self {
            Self::new()
        }
    }
    impl StableHasher {
        pub const fn new() -> Self {
            Self(0xcbf29ce484222325)
        }
        pub fn write(&mut self, bytes: &[u8]) {
            for &b in bytes {
                self.0 = (self.0 ^ b as u64).wrapping_mul(0x100000001b3);
            }
        }
        pub fn write_u64(&mut self, value: u64) {
            self.write(&value.to_le_bytes());
        }
        pub fn finish(&self) -> u64 {
            self.0
        }
    }
    /// Stable seed for one logical key: equal keys hash equally across builds,
    /// and the discriminant byte keeps different variants from colliding.
    pub fn key_seed(key: crate::Key) -> u64 {
        let mut hash = StableHasher::new();
        match key {
            crate::Key::Static(s) => {
                hash.write(&[0]);
                hash.write(s.as_bytes());
            }
            crate::Key::Number(n) => {
                hash.write(&[1]);
                hash.write_u64(n);
            }
            crate::Key::Auto(n) => {
                hash.write(&[2]);
                hash.write_u64(n as u64);
            }
            crate::Key::Generated(n) => {
                hash.write(&[3]);
                hash.write_u64(n);
            }
        }
        hash.finish()
    }
}

/// Recommended imports for application and custom widget modules.
pub mod prelude {
    pub use crate::Bitmap;
    pub use crate::materials::{backdrop_blur, scroll_edge};
    pub use crate::widgets::command::{CommandItem, CommandPalette, command_palette};
    pub use crate::widgets::{
        ALERT_DISMISSED, Avatar, CalendarResponse, CheckboxGroupItem, ClothMotion, ClothSurface,
        ComboboxBase, ComboboxResult, ContextMenuState, EditableText, EditableTextResponse, Field,
        FindResponse, GridReorder, GridView, GridViewResponse, LoadingKind, LoadingOptions,
        MeterLevels, MeterOptions, NavEntryAppearance, NetImageOptions, NetImageSource, Outline,
        OutlineResponse, OutlineRow, OutlineState, OutlineTable, OutlineTableResponse,
        OutlineTableState, Panel, ProgressOptions, RubyText, SearchResponse, Segment, Segmented,
        SegmentedTrack, Segments, SlideEdge, SplitButton, SplitButtonResponse,
        SuggestionFieldOptions, SuggestionResponse, SwitchTransition, Tab, TabList, Table,
        TableCellCommand, TableCellRange, TableCellsStyle, TableColumn, TableColumnSpec,
        TableHeaderCommand, TableLayout, TableReorder, TableResponse, TableSort, TableState, Tabs,
        Toast, ToastEvent, ToastHost, ToastKind, ToastTiming, ToggleButton, ToggleButtonResponse,
        ToggleGroup, TokenField, TokenFieldResponse, Tone, accordion, accordion_base,
        accordion_item, accordion_item_with_response, alert, alert_dialog, animated_switch,
        animated_switch_with, autocomplete, autocomplete_with, avatar, back_button, badge,
        badge_colored, badge_tone, bitmap, breadcrumbs, breadcrumbs_named, button, button_base,
        calendar, calendar_browse, calendar_content, calendar_with, checkbox, checkbox_base,
        checkbox_group, checkbox_indicator, checkbox_state, checkbox_state_base, chip, choice,
        cloth_surface, collapsible, collapsible_base, collapsible_with_response, color_picker,
        color_well, column, combobox, combobox_base, combobox_with, context_menu_base, date_input,
        date_input_with, date_picker_button, decimal_input, dialog_base, divider, drag_area,
        drag_area_content, editable_text, empty_state, field, fieldset, fieldset_group, find_bar,
        form, forward_button, grid, grid_view, icon, image, link, link_url, loading_indicator,
        menu, menu_base, menu_button, menu_group, menu_item, menu_panel_style, meter, meter_with,
        modal, native_split_button, nav_entry, nav_entry_with_appearance, nav_item, nav_menu,
        net_image, notification, number_input, numeric_text, numeric_text_with, outline,
        outline_table, pagination, panel, popover, popover_base, primary_split_button, progress,
        progress_bar, progress_ring, progress_ring_sized, progress_with, property_field, radio,
        radio_base, radio_group, radio_group_layout, range_slider, rating, rating_labeled,
        route_link, row, ruby_text, scroll, scroll_both, scroll_horizontal, search_box,
        search_field, segmented, segmented_base, segmented_control, select, select_base, separator,
        settings_row, settings_section, shader, sidebar, sidebar_choice, sidebar_choice_with,
        sidebar_item, sidebar_section, skeleton, slider, slider_base, sliding_pane,
        sliding_pane_with, spacer, spinner, spinner_with, split, split_button, split_pane,
        split_percent, split_vertical, split_vertical_percent, stat, step_slider, stepper,
        stepper_labeled, submenu, submenu_base, svg, svg_source, switch, switch_base, table,
        table_header, table_row, tabs, tabs_base, tag, text, text_area, text_area_base, text_input,
        text_input_base, text_input_string, time_input, toast_viewport, toast_viewport_base,
        toggle_base, toggle_button, toggle_group, token_field, toolbar, toolbar_spacer, tooltip,
        tooltip_base, tree, tree_base, tree_disclosure, tree_item, tree_item_base,
        variable_virtual_list, virtual_list, web_view,
    };
    pub use crate::widgets::{MenuItemContent, SplitLimits, SplitPane};
    pub use crate::{
        AUTO, Align, Animation, AttachmentPoint, BackdropBlur, BoxSizing, CalendarDate,
        CarouselMotion, CheckState, Color, CursorStyle, Direction, Display, DisplayPreferences,
        Edges, Elevation, FlexDirection, FlexWrap, FocusAxis, FontFamily, GlassStyle, GridFlow,
        GridLine, GridTemplate, ImageFit, ImplicitKey, InnerResponse, InputNavigation,
        InputResponse, Justify, KeyEvent, KeyLocation, KeyPhase, Length, LiquidGlass, Metrics,
        ModalState, Modifiers, Motion, NodeHandle, PinnedRect, Placement, PopoverAnchor,
        PopoverState, Position, Presentation, REPEAT_FOREVER, Response, Route, Router,
        RouterTransition, ScrollAlign, ScrollEdgeSide, ScrollIntoViewOptions, ScrollPosition,
        ScrollState, SelectOption, SelectResponse, ShaderAsset, Shortcut, ShortcutMap,
        SliderResponse, Snap, SpringOptions, StandardShortcut, Style, SvgAsset, TextBuffer,
        TextClientEdit, TextInputCharacterRect, TextInputClient, TextInputSnapshot,
        TextReplacement, Theme, TimeOfDay, Timeline, TimelineOffset, TimelineOptions,
        ToggleResponse, Track, TrackSize, Tween, UiContext, ValueControlResponse, VirtualList,
        VirtualListResponse, VisibleRegion, Widget, after_previous, at_label, at_time, component,
        fr, minmax, percent, px, text, with_previous,
    };
    pub use crate::{
        ContextMenuCommand, ContextMenuItem, ContextMenuSelection, DragImage, DragResponse,
        DropAction, DropData, DropFormat, DropResponse, MenuMark, NativeDragOffer,
        NativeDragOptions, NativeDragOutcome, NativeDragResponse, NativeDrop, NativeDropResponse,
    };
    pub use crate::{CornerRadii, LinearGradient};
}

mod capabilities;
pub use capabilities::Capabilities;

/// Portable style translation shared by native-widget backends.
#[cfg(feature = "taffy")]
pub mod taffy_layout;
