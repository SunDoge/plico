//! Basic flow and scroll containers. MyGO ui/widgets.go, revision 74c3f26d.
use crate::{Align, Color, FlexDirection, Kind, Layout, UiContext};

/// Take an equal share of free space on the parent's main axis.
#[crate::component]
pub fn spacer(cx: &mut UiContext) {
    cx.column().grow(1.).end();
}

/// Draw a one-DIP line across the parent's cross axis.
#[crate::component]
pub fn divider(cx: &mut UiContext) {
    let parent = cx.engine.node(cx.parent).expect("mounted parent");
    let horizontal_flow = match parent.style.layout.flex_direction {
        Some(direction) => matches!(direction, FlexDirection::Row | FlexDirection::RowReverse),
        None => matches!(parent.kind, Kind::Row | Kind::ButtonBase),
    };
    let line = cx
        .column()
        .align_self(Align::Stretch)
        .shrink(0.)
        .background(Color::Border);
    if horizontal_flow {
        line.width(1.).end();
    } else {
        line.height(1.).end();
    }
}

/// A column with a vertical scrollport.
pub fn scroll<'u, 'e>(cx: &'u mut UiContext<'e>) -> Layout<'u, 'e> {
    cx.column().scroll_y(true)
}

/// A row with a horizontal scrollport.
pub fn scroll_horizontal<'u, 'e>(cx: &'u mut UiContext<'e>) -> Layout<'u, 'e> {
    cx.row().scroll_x(true)
}

/// A column with both scrolling axes enabled.
pub fn scroll_both<'u, 'e>(cx: &'u mut UiContext<'e>) -> Layout<'u, 'e> {
    cx.column().scroll_x(true).scroll_y(true)
}
