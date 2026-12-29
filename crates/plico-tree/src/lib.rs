//! Plico v2 core: minimal `Ui` cursor, owned value builders, compile-time
//! component identities, and an open retained [`Widget`] tree.

pub mod chart;
pub mod dialogs;

extern crate self as plico_tree;

/// Compose optional changes on an owned builder, including application-defined
/// builders. No retained wrapper or runtime condition is added to the tree.
pub trait BuilderExt: Sized {
    /// Apply a style or configuration only when the condition is true.
    #[inline]
    fn when(self, condition: bool, apply: impl FnOnce(Self) -> Self) -> Self {
        if condition { apply(self) } else { self }
    }

    /// Apply an optional value without moving the builder into a second branch.
    #[inline]
    fn when_some<T>(self, value: Option<T>, apply: impl FnOnce(Self, T) -> Self) -> Self {
        match value {
            Some(value) => apply(self, value),
            None => self,
        }
    }
}

impl<T> BuilderExt for T {}

/// An immediate UI component with a caller-owned identity namespace.
pub trait Component {
    type Response;

    fn show(self, ui: &mut Ui<'_>) -> Self::Response;

    /// Attach an immediate update before passing the component to a container.
    /// Activation requests a rebuild. No callback or borrow survives `show`.
    #[inline]
    fn on_click(self, update: impl FnOnce()) -> impl Component<Response = bool>
    where
        Self: Sized,
        Self::Response: AsRef<crate::Response>,
    {
        component_view(move |ui| self.show(ui).as_ref().on_click(ui, update))
    }

    /// Toggle a flag on activation. The resulting component reports the click.
    #[inline]
    fn toggle_on_click(self, value: &mut bool) -> impl Component<Response = bool>
    where
        Self: Sized,
        Self::Response: AsRef<crate::Response>,
    {
        component_view(move |ui| self.show(ui).as_ref().toggle_on_click(ui, value))
    }
}

impl<F, R> Component for F
where
    F: FnOnce(&mut Ui<'_>) -> R,
{
    type Response = R;

    fn show(self, ui: &mut Ui<'_>) -> R {
        self(ui)
    }
}

/// Construct a component from a closure that borrows its ordinary Rust inputs.
pub fn component_view<R>(view: impl FnOnce(&mut Ui<'_>) -> R) -> impl Component<Response = R> {
    view
}

#[doc(hidden)]
pub use key::component_site as __component_site;
mod accessibility;
mod embedded_view;
pub mod key;
mod layout_measurements;
mod local_state;
mod native_drag_source;
mod native_drop;
mod persisted_state;
mod presentation;
mod rebuild;
mod router;
mod selection;
mod shared_layout;
pub mod source;
pub mod style;
mod style_motion;
pub mod testing;
mod tooltip;
pub mod tree;
pub mod ui;
mod visibility;
pub mod widget;
pub mod widgets;

pub use accessibility::AccessibleReference;
pub use dialogs::{DialogChoice, DialogError, NativeDialog};
pub use key::{Key, NodeId};
pub use persisted_state::{LocalState, StorageError};
pub use plico::{CheckState, Revision, Snap, Versioned};
pub use plico_macros::component;
pub use plico_renderer::Scene;
pub use presentation::{LivePose, Presentation};
pub use rebuild::RebuildHandle;
pub use router::Router;
pub use source::{TreeSource, TreeView};
pub use style::{
    AUTO, Align, BoxStyle, Color, CursorStyle, Edges, Elevation, FULL, FlexDirection, FrameTime,
    Justify, Length, LiquidGlass, Metrics, Position, Theme, fr, percent, px,
};
pub use testing::TreeTester;
pub use tree::{GestureAxis, Tree, TreeFrameStats};
pub use ui::Ui;
pub use widget::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, InnerResponse, LayoutCx, PaintCx,
    Point, Response, Size, Widget, WidgetSpec,
};

/// Convenient imports for Plico v2 views.
pub mod prelude {
    pub use crate::widgets::liquid;
    pub use crate::widgets::{animated_content, animated_number, presence};
    pub use crate::{
        AUTO, Align, BuilderExt, CheckState, Color, Component, CursorStyle, DialogChoice,
        DialogError, Edges, Elevation, FULL, FrameTime, Justify, Length, LiquidGlass, LivePose,
        Metrics, NativeDialog, Position, Response, Revision, Router, Snap, Theme, TreeSource,
        TreeView, Ui, Versioned, component, component_view, fmt, fr, percent, px,
        widgets::{
            AlertButton, AlertChoice, CanvasFrame, CheckboxGroupItem, CodeResponse, CommandItem,
            CommandPalette, DateRange, DateRangeInput, DragAreaResponse, DragEnd,
            DropTargetResponse, FindAction, Gauge, InputNavigation, LoadingKind, LoadingOptions,
            MenuItem, MeterLevels, MeterOptions, OneTimeCodeInput, PreviewCard, ProgressOptions,
            RangeCalendar, RecorderResponse, ScrollAxis, ScrollViewport, ScrubArea, ScrubResponse,
            SelectOption, Selection, ShortcutRecorder, SplitAction, SplitLimits, SpringDragState,
            TableColumn, TextInputResponse, Tone, VirtualListSnap, VirtualSnapTargets, accordion,
            accordion_item, alert, alert_dialog, anchored_popover, animated_image, aspect_fit,
            autocomplete, avatar, back_button, backdrop_blur, badge, bitmap, box_, breadcrumbs,
            button, button_base, calendar, canvas, checkbox, checkbox_base, checkbox_group, chip,
            choice, cloth_surface, collapsible, color_picker, color_well, column, combobox,
            command_palette, context_menu, control_row, data_table, date_input, date_range_input,
            decimal_input, divider, drag_area, drag_drop_scope, drag_source, draggable_box,
            drop_target_for, each, editable_text, empty_state, field, fieldset, find_bar, form,
            forward_button, game_surface, gauge, glass_surface, grid, grid_view, hosted, icon,
            image, inspector, link, loading_indicator, menu, modal, native_drop_target,
            native_menu_button, nav_menu, navigation_entry, net_image, notification, number_input,
            numeric_text, one_time_code_input, outline, pagination, panel, password_input,
            popover_at, preview_card, progress_bar, progress_ring, property_field, radio_group,
            range_calendar, range_slider, rating, row, ruby_text, scroll, scroll_edge, scrub_area,
            search_field, segmented, select, settings_row, settings_section, shader,
            shortcut_recorder, sidebar, sidebar_choice, sidebar_entry, sidebar_section, skeleton,
            slider, spacer, spinner, split_button, split_pane, stat, stepper, svg, svg_source,
            switch, switch_base, table_header, table_row, tabs, tag, text, text_area, text_fmt,
            text_input, time_input, toast, toast_host, toast_viewport, toggle_button, toggle_group,
            token_field, toolbar, tree, tree_item, virtual_grid_view, web_view,
        },
    };
    pub use plico::materials::{BackdropBlur, ScrollEdgeSide};
    pub use plico::widgets::{
        ClothMotion, ClothSurface, NetImageOptions, NetImageSource, OutlineState, TableColumnSpec,
        TableState, Toast, ToastHost,
    };
    pub use plico::{
        Animated, Animation, DragBounds, Easing, ImageFit, ListItemFrame, Placement, Route,
        SpringOptions, TimelineOptions, Tween, after_previous, at_label, at_time, nearest_snap,
        nearest_snap_point, with_previous,
    };
    pub use std::time::Duration;
}
