//! Plico v2 core: minimal `Ui` cursor, owned value builders, `#[track_caller]`
//! zero-macro identity, and an open, hierarchical retained [`Widget`] tree.

pub mod key;
pub mod source;
pub mod style;
pub mod testing;
pub mod tree;
pub mod ui;
pub mod widget;
pub mod widgets;

pub use key::{Key, NodeId};
pub use source::{TreeSource, TreeView};
pub use style::{
    AUTO, Align, BoxStyle, Color, Edges, Elevation, FlexDirection, FrameTime, Justify, Length,
    LiquidGlass, Metrics, Position, Theme, fr, px,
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
    pub use crate::{
        AUTO, Align, Color, Edges, Elevation, FrameTime, Justify, Length, LiquidGlass, Metrics,
        Position, Response, Theme, TreeSource, TreeView, Ui, fmt, fr, px,
        widgets::{
            AlertChoice, FindAction, InputNavigation, SplitAction, TableColumn, TextInputResponse,
            Tone, accordion, alert, alert_dialog, aspect_fit, avatar, badge, bitmap, box_,
            breadcrumbs, button, button_base, calendar, checkbox, checkbox_group, chip,
            collapsible, color_picker, color_well, column, combobox, command_palette, date_input,
            decimal_input, divider, editable_text, empty_state, field, find_bar, form, grid,
            hosted, icon, menu_button, modal, number_input, panel, popover, progress, radio,
            radio_group, range_slider, row, scroll, search_field, segmented, select, sidebar,
            skeleton, slider, spacer, split_button, split_pane, stat, stepper, svg, svg_source,
            switch, table_header, table_row, tabs, tag, text, text_area, text_fmt, text_input,
            time_input, toast, toast_host, toggle_button, token_field, toolbar, tooltip, tree_item,
        },
    };
}
