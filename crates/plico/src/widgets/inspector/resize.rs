//! Right dock geometry follows MyGO ui/inspector.go and ui/inspector_panel.go.
use crate::{LocalState, SplitAxis, WidgetRole, prelude::*};

const MIN_PANEL: f32 = 260.;
const MIN_CONTENT: f32 = 160.;
const NARROW: f32 = 520.;

pub(super) fn below(viewport_width: f32, mobile: bool) -> bool {
    mobile && viewport_width < NARROW
}

pub(super) fn width(available: f32, requested: f32) -> f32 {
    if available < NARROW {
        available / 2.
    } else {
        requested.clamp(MIN_PANEL, available - MIN_CONTENT)
    }
}

pub(super) fn handle(cx: &mut UiContext, available: f32, panel: f32, requested: &LocalState<f32>) {
    if available < NARROW {
        return;
    }
    let leading = available - panel;
    let mut position = f64::from(leading);
    let response = cx.value_control_with(
        "Inspector divider",
        &mut position,
        f64::from(MIN_CONTENT)..=f64::from(available - MIN_PANEL),
        0.,
        WidgetRole::Separator,
        FlexDirection::Row,
        |mut style| {
            style.split_axis = Some(SplitAxis::Horizontal);
            style.cursor = Some(CursorStyle::EwResize);
            style.layout.direction = Direction::Ltr;
            style.layout.position = Position::Absolute;
            style.set_edge("inset", "left", (leading - 3.).into());
            style.set_edge("inset", "top", 0.into());
            style.set_edge("inset", "bottom", 0.into());
            style.set_dimension("width", 6.into());
            style
        },
        |_, _| {},
    );
    if response.input() {
        requested.set(available - position as f32);
        cx.request_rebuild();
    }
}
