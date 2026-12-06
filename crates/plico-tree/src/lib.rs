//! Plico v2 core: minimal `Ui` cursor, owned value builders, `#[track_caller]`
//! zero-macro identity, and an open, hierarchical retained [`Widget`] tree.

pub mod key;
pub mod source;
pub mod style;
pub mod tree;
pub mod ui;
pub mod widget;
pub mod widgets;

pub use key::{Key, NodeId};
pub use source::{TreeSource, TreeView};
pub use style::{
    AUTO, Align, BoxStyle, Color, Edges, FlexDirection, FrameTime, Justify, Length, Metrics, Theme,
    fr, px,
};
pub use tree::{Tree, TreeFrameStats};
pub use ui::Ui;
pub use widget::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, InnerResponse, LayoutCx, PaintCx,
    Point, Response, Size, Widget, WidgetSpec,
};

/// Convenient imports for Plico v2 views.
pub mod prelude {
    pub use crate::{
        AUTO, Align, Color, Edges, FrameTime, Justify, Length, Metrics, Response, Theme,
        TreeSource, TreeView, Ui, fmt, fr, px,
        widgets::{
            aspect_fit, bitmap, box_, button, button_base, checkbox, column, divider, field, form,
            grid, icon, modal, row, scroll, slider, spacer, svg, switch, text, text_fmt,
            text_input,
        },
    };
}
