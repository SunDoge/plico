//! Built-in owned widget builders.
//!
//! All built-in widgets use the exact same [`crate::Widget`] + [`crate::WidgetSpec`]
//! protocol available to application and third-party crates.

// All leaf builders can cross the same component boundary as a user's view.
// Forward to the inherent method to keep one mount implementation, including
// its response type, without requiring a trait import at existing leaf sites.
macro_rules! leaf_component {
    // A plain styled leaf needs no custom declaration logic.
    (styled $ty:ty $(where $($bounds:tt)*)?) => {
        impl $(<$($bounds)*>)? $ty {
            $crate::impl_box_style_methods!(style);

            pub fn show(self, ui: &mut $crate::Ui<'_>) {
                ui.widget(self);
            }
        }
        leaf_component!($ty => () $(where $($bounds)*)?);
    };
    ($ty:ty => $response:ty $(where $($bounds:tt)*)?) => {
        impl $(<$($bounds)*>)? $crate::Component for $ty {
            type Response = $response;

            #[inline]
            #[deny(unconditional_recursion)]
            fn show(self, ui: &mut $crate::Ui<'_>) -> Self::Response {
                Self::show(self, ui)
            }
        }
    };
}

// A component is consumed once, at the same point as a normal child closure.
// Keep the container's result shape (including Option and InnerResponse).
macro_rules! child_component {
    // Standard containers expose their own response alongside the child result.
    (container) => {
        child_component!($crate::InnerResponse<C::Response>);

        pub fn show<R>(
            self,
            ui: &mut $crate::Ui<'_>,
            children: impl FnOnce(&mut $crate::Ui<'_>) -> R,
        ) -> $crate::InnerResponse<R> {
            let (_, response, inner) = ui.container(self, children);
            $crate::InnerResponse { inner, response }
        }
    };
    ($output:ty) => {
        child_component!(show => $output);
    };
    ($mount:ident => $output:ty) => {
        /// Compose a child without borrowing the UI until the resulting component is shown.
        /// Use a child closure for multiple children or access to the child context.
        #[inline]
        pub fn child<C: $crate::Component>(
            self,
            child: C,
        ) -> impl $crate::Component<Response = $output> {
            $crate::component_view(move |ui| self.$mount(ui, |ui| child.show(ui)))
        }
    };
}

/// Separate declaration identity from retained data. Rows and drag sources
/// share this mount contract, but choose their own field invalidation rules.
struct Keyed<W> {
    key: Option<crate::Key>,
    widget: W,
}

macro_rules! mount_keyed {
    ($widget:ty) => {
        $crate::widget::keyed_spec!($widget => ());

        fn mount(self) -> (Self::Widget, ()) {
            (self.widget, ())
        }
    };
}

// Compare a group in declaration order. On the first difference replace
// the whole group, preserving the allocation of every field on a clean frame.
macro_rules! update_fields {
    ($current:ident, $next:ident, STYLE => $style:ident) => {
        $current.$style.update($next.$style)
    };
    ($current:ident, $next:ident, SYNC => $($field:ident),+) => {{
        $($current.$field = $next.$field;)+
        $crate::DirtyFlags::empty()
    }};
    ($current:ident, $next:ident, $flags:ident => $($field:ident),+ $(,)?) => {
        $crate::DirtyFlags::$flags.only_if(update_fields!($current, $next, $($field),+))
    };
    ($current:ident, $next:ident, $($field:ident),+ $(,)?) => {
        if $($current.$field != $next.$field)||+ {
            $($current.$field = $next.$field;)+
            true
        } else {
            false
        }
    };
}

// Partition every input by the work it invalidates. STYLE delegates to
// BoxStyle, SYNC refreshes event data without invalidating any caches.
// A distinct widget can keep additional state that is initialized only once.
macro_rules! retain_fields {
    ($widget:ident { $($flags:ident => $($field:ident),+;)+ }) => {
        retain_fields!(@mount $widget { $($($field,)+)+ });

        fn update(self, widget: &mut Self::Widget) -> ($crate::DirtyFlags, ()) {
            // No ".." here: adding a field requires choosing its invalidation.
            let Self { $($($field: _,)+)+ } = &self;
            let dirty = $crate::DirtyFlags::empty()
                $(| update_fields!(widget, self, $flags => $($field),+))+;
            (dirty, ())
        }
    };
    (@mount Self { $($field:ident,)+ }) => {
        $crate::widget::mount_self!();
    };
    (@mount $widget:ident { $($field:ident,)+ }) => {
        type Widget = $widget;
        type Response = ();

        fn mount(self) -> (Self::Widget, ()) {
            ($widget { $($field: self.$field,)+ ..Default::default() }, ())
        }
    };
}

mod axis;
pub(crate) mod click_sequence;
mod cloth;
mod control_motion;
mod editable_text;
mod external_surface;
mod feedback;
pub use control_motion::{StateLayer, SwitchMotion};
mod field_frame;
pub use cloth::cloth_surface;
pub use editable_text::{EditableText, EditableTextResponse, editable_text};
pub use external_surface::{ExternalSurfaceView, external_surface};
mod glass_surface;
pub use glass_surface::glass_surface;
mod alert_dialog;
mod animated_image;
pub mod aspect_fit;
mod avatar;
mod backdrop;
pub mod button;
mod calendar;
mod canvas;
mod checkbox_face;
mod checkbox_group;
mod choice;
mod color_picker;
mod command_palette;
mod control_label;
pub use command_palette::{CommandItem, CommandPalette, command_palette};
mod branch_disclosure;
mod collection_surface;
pub(crate) mod context_menu;
pub mod data;
mod data_table;
mod date_input;
mod decimal_input;
mod disclosure;
mod discrete_control;
pub(crate) mod drag;
pub mod flex;
pub mod form;
mod game_surface;
pub mod grid;
pub mod hosted;
pub mod image;
mod image_flight;
mod indicator;
pub mod input;
mod inset_shadow;
pub(crate) mod inspector;
pub mod interaction;
pub use interaction::{CodeResponse, OneTimeCodeInput, one_time_code_input};
mod intrinsic_table;
pub mod kit;
pub mod liquid;
mod loading;
mod match_face;
mod menu;
pub mod mobile;
pub(crate) mod native_drop;
pub(crate) mod native_menu;
mod navigation;
mod number_input;
mod numeric_text;
mod option_rows;
pub mod overlay;
mod overlay_presence;
pub mod overlays;
mod panel_glass;
pub(crate) use match_face::{FaceFlight, MatchFace};
mod picture_motion;
mod popup;
mod range_slider;
mod reveal;
pub mod scroll;
pub(crate) mod shortcut_recorder;
pub use shortcut_recorder::{RecorderResponse, ShortcutRecorder, shortcut_recorder};
mod preview_card;
pub use preview_card::{PreviewCard, preview_card};
mod scrub;
pub use scrub::{ScrubArea, ScrubResponse, scrub_area};
mod search;
mod select;
mod select_input;
mod selection;
pub mod shader;
pub mod slider;
mod slider_track;
mod split_button;
mod split_pane;
mod suggestions;
pub mod svg;
pub mod text;
mod time_input;
pub mod toggle;
pub(crate) mod toggle_group;
pub(crate) mod toolbar;
mod tree;
mod virtual_grid;
mod virtual_list;
pub(crate) use virtual_list::EmbeddedRows;

pub use alert_dialog::{AlertButton, AlertChoice, alert_dialog};
pub use animated_image::{AnimatedImageView, animated_image};
pub use aspect_fit::{AspectFit, AspectFitWidget, aspect_fit};
pub use avatar::{Avatar, avatar};
pub use backdrop::{Backdrop, backdrop_blur, scroll_edge};
pub use button::{
    Button, ButtonVariant, ButtonWidget, button, button_base, checkbox_base, switch_base,
};
pub use calendar::{Calendar, CalendarResponse, calendar};
pub use canvas::{Canvas, CanvasFrame, canvas};
pub use checkbox_group::{CheckboxGroupItem, checkbox_group};
pub use choice::{Choice, choice};
pub use color_picker::{ColorPicker, ColorWell, color_picker, color_well};
pub use context_menu::{ContextMenu, context_menu};
pub use data::{RubyText, grid_view, link, pagination, ruby_text, settings_row, settings_section};
pub use data_table::{DataTable, Outline, data_table, outline};
mod date_range;
pub use date_input::{DateInput, date_input};
pub use date_range::{DateRange, DateRangeInput, RangeCalendar, date_range_input, range_calendar};
pub use decimal_input::{DecimalInput, decimal_input};
pub use disclosure::{
    Accordion, Disclosure, DisclosurePose, accordion, accordion_item, collapsible, disclosure_panel,
};
pub use discrete_control::{rating, rating_base, stepper};
pub use drag::{
    DragArea, DragAreaResponse, DragEnd, DragSource, DraggableBox, DropTargetResponse,
    NativeDragArea, SpringDragState, drag_area, drag_drop_scope, drag_source, draggable_box,
    drop_target_for,
};
pub use feedback::{Tone, alert, badge, notification};
pub use flex::{BoxBuilder, Flex, FlexWidget, box_, column, control_row, divider, row, spacer};
pub use form::{
    Field, FieldWidget, Fieldset, Form, FormWidget, PropertyField, field, fieldset, form,
    property_field,
};
pub use game_surface::game_surface;
pub use grid::{Grid, GridWidget, grid};
pub use hosted::{Hosted, HostedWidget, hosted};
pub use image::{
    BitmapView, BitmapWidget, ImageAssetWidget, ImageView, NetImage, NetImageWidget, bitmap, image,
    net_image,
};
pub use image_flight::SharedImage;
pub use indicator::{
    Gauge, MeterLevels, MeterOptions, ProgressBar, ProgressOptions, ProgressRing, Spinner, gauge,
    progress_bar, progress_ring, spinner,
};
pub use input::{
    InputNavigation, TextInput, TextInputResponse, TextInputWidget, password_input, text_area,
    text_input,
};
pub use inset_shadow::{InsetShadow, inset_shadow};
pub use inspector::{InspectorControls, inspector};
pub use intrinsic_table::{
    IntrinsicTable, IntrinsicTableCells, IntrinsicTableRows, intrinsic_table,
};
pub use kit::{
    Panel, TableColumn, TableRow, Tag, chip, empty_state, panel, skeleton, stat, table_header,
    table_row, tag, toast,
};
pub use loading::{LoadingIndicator, LoadingKind, LoadingOptions, loading_indicator};
pub use menu::{Menu, MenuItem, menu};
pub use native_drop::{NativeDropTarget, NativeDropTargetResponse, native_drop_target};
pub use native_menu::{NativeMenuButton, native_menu_button};
pub use navigation::{
    Breadcrumbs, Sidebar, SidebarChoice, SidebarEntry, SidebarSection, back_button, breadcrumbs,
    forward_button, nav_menu, navigation_entry, sidebar, sidebar_choice, sidebar_entry,
    sidebar_section,
};
pub use number_input::{NumberInput, number_input};
pub use numeric_text::{NumericText, numeric_text};
pub use overlay::{Modal, ModalWidget, modal};
pub use overlays::{ToastViewport, ToggleButton, toast_host, toast_viewport, toggle_button};
pub use panel_glass::BoundGlass;
pub use popup::{AnchoredPopover, anchored_popover, popover_at};
pub use range_slider::{RangeSlider, range_slider};
pub use reveal::{Reveal, reveal};
pub use scroll::{
    Scroll, ScrollAxis, ScrollViewport, ScrollWidget, VirtualListSnap, VirtualSnapTargets, scroll,
};
pub use search::{FindAction, FindBar, SearchField, find_bar, search_field};
pub use select::{Select, SelectOption, select};
pub use selection::{Selection, radio_group, segment_button, segment_track, segmented, tabs};
pub use shader::{Shader, ShaderWidget, shader};
pub use slider::{PageControl, Slider, SliderWidget, page_control, slider};
pub use split_button::{SplitAction, SplitButton, split_button};
pub use split_pane::{SplitLimits, SplitPane, split_pane};
pub use suggestions::{
    SuggestionField, SuggestionResponse, TokenField, autocomplete, combobox, token_field,
};
pub use svg::{BoundIcon, Svg, SvgWidget, icon, svg, svg_source};
pub use text::{FormattedText, Text, TextHighlight, TextWidget, text, text_fmt};
pub use time_input::{TimeInput, time_input};
pub use toggle::{CheckboxValue, Toggle, ToggleWidget, checkbox, switch};
pub use toggle_group::{ToggleGroup, toggle_group};
pub use toolbar::{Toolbar, toolbar};
pub(crate) use tree::{TreeItemWidget, TreeWidget};
pub use tree::{tree, tree_item, tree_with_label};
pub use virtual_grid::{VirtualGridView, virtual_grid_view};
pub use virtual_list::{Each, EachSource, each};

pub mod web_view;
pub use web_view::web_view;

mod replacement;
pub use replacement::{AnimatedContent, Presence, animated_content, presence};
mod animated_number;
pub use animated_number::{AnimatedNumber, animated_number};
