//! Plico v2 core: minimal `Ui` cursor, owned value builders, `#[track_caller]`
//! identity with optional component namespaces, and an open retained [`Widget`] tree.

pub mod chart;
mod embedded_view;
pub mod key;
mod native_drag_source;
mod native_drop;
mod presentation;
mod rebuild;
mod selection;
pub mod source;
pub mod style;
pub mod testing;
mod tooltip;
pub mod tree;
pub mod ui;
mod visibility;
pub mod widget;
pub mod widgets;

pub use key::{Key, NodeId};
pub use plico::{CheckState, component};
pub use plico_renderer::Scene;
pub use presentation::Presentation;
pub use rebuild::RebuildHandle;
pub use source::{TreeSource, TreeView};
pub use style::{
    AUTO, Align, BoxStyle, Color, CursorStyle, Edges, Elevation, FlexDirection, FrameTime, Justify,
    Length, LiquidGlass, Metrics, Position, Theme, fr, px,
};
pub use testing::TreeTester;
pub use tree::{Tree, TreeFrameStats};
pub use ui::Ui;
pub use widget::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, InnerResponse, LayoutCx, PaintCx,
    Point, Response, Size, Widget, WidgetSpec,
};

/// Convenient imports for Plico v2 views.
pub mod prelude {
    pub use crate::widgets::liquid;
    pub use crate::{
        AUTO, Align, CheckState, Color, CursorStyle, Edges, Elevation, FrameTime, Justify, Length,
        LiquidGlass, Metrics, Position, Response, Theme, TreeSource, TreeView, Ui, component, fmt,
        fr, px,
        widgets::{
            AlertButton, AlertChoice, CanvasFrame, CheckboxGroupItem, CommandItem, CommandPalette,
            DragAreaResponse, DragEnd, DropTargetResponse, FindAction, InputNavigation,
            LoadingKind, LoadingOptions, MenuItem, MeterLevels, MeterOptions, ProgressOptions,
            ScrollAxis, SelectOption, Selection, SplitAction, SplitLimits, SpringDragState,
            TableColumn, TextInputResponse, Tone, accordion, accordion_item, alert, alert_dialog,
            anchored_popover, animated_image, aspect_fit, autocomplete, avatar, back_button,
            backdrop_blur, badge, bitmap, box_, breadcrumbs, button, button_base, calendar, canvas,
            checkbox, checkbox_base, checkbox_group, chip, choice, cloth_surface, collapsible,
            color_picker, color_well, column, combobox, command_palette, context_menu, data_table,
            date_input, decimal_input, divider, drag_area, drag_drop_scope, drag_source,
            draggable_box, drop_target_for, editable_text, empty_state, field, fieldset, find_bar,
            form, forward_button, game_surface, glass_surface, grid, grid_view, hosted, icon,
            image, inspector, link, loading_indicator, menu, meter, meter_with, modal,
            native_drop_target, native_menu_button, nav_menu, navigation_entry, net_image,
            notification, number_input, numeric_text, outline, outline_row, outline_table,
            pagination, panel, password_input, progress, progress_bar, progress_ring,
            progress_ring_sized, progress_with, property_field, radio_group, range_slider, rating,
            row, ruby_text, scroll, scroll_edge, search_field, segmented, select, settings_row,
            settings_section, shader, sidebar, sidebar_choice, sidebar_entry, sidebar_section,
            skeleton, slider, spacer, spinner, spinner_with, split_button, split_pane, stat,
            stepper, svg, svg_source, switch, switch_base, table_header, table_row, tabs, tag,
            text, text_area, text_fmt, text_input, time_input, toast, toast_host, toast_viewport,
            toggle_button, token_field, toolbar, tree, tree_item, variable_virtual_list,
            virtual_grid_view, virtual_list, virtual_list_keyed, web_view,
        },
    };
    pub use plico::materials::{BackdropBlur, ScrollEdgeSide};
    pub use plico::widgets::{
        ClothMotion, ClothSurface, NetImageOptions, NetImageSource, OutlineState,
        OutlineTableState, TableColumnSpec, TableState, Toast, ToastHost,
    };
    pub use plico::{
        Animation, DragBounds, Easing, ImageFit, ListItemFrame, Placement, Route, Router,
        SpringOptions, TimelineOptions, Tween, after_previous, at_label, at_time, nearest_snap,
        nearest_snap_point, with_previous,
    };
}
