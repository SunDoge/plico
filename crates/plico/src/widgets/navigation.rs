//! Navigation paths ported from MyGO's `ui` package.
use crate::WidgetRole;
mod breadcrumbs;
mod history;
use crate::prelude::*;
pub use breadcrumbs::{breadcrumbs, breadcrumbs_named};
pub use history::{back_button, forward_button};

/// An accent-colored link with a continuous underline on hover.
/// Activate it with a click or Enter, then handle navigation in the caller.
pub fn link(cx: &mut UiContext, label: &str) -> crate::Response {
    let m = cx.theme().metrics;
    link_base(cx, label)
        .color(Color::Accent)
        .children(|cx| {
            let hovered = cx.hovered();
            let _ = text(cx, label)
                .font_size(m.font_size)
                .no_wrap()
                .underline(hovered)
                .semantic_hidden();
        })
        .response
}

/// An external link opened by the window host on activation.
pub fn link_url(cx: &mut UiContext, label: &str, url: &str) -> crate::Response {
    let response = link(cx, label);
    if response.clicked() {
        cx.open_url(url);
    }
    response
}

/// A link to a typed destination. Activation pushes it onto the router's history.
pub fn route_link<Route: Copy + Eq>(
    cx: &mut UiContext,
    label: &str,
    router: &mut crate::Router<Route>,
    destination: Route,
) -> crate::Response {
    let response = link(cx, label);
    if response.clicked() && router.current() != destination {
        router.go(destination);
        cx.request_rebuild();
    }
    response
}

/// Pointer and keyboard activation for a link with custom contents.
pub fn link_base<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    label: &'s str,
) -> crate::ButtonBase<'u, 'e, 's> {
    button_base(cx, label).semantic_role(WidgetRole::Link)
}

fn draw_chevron(
    cx: &mut UiContext,
    start: f64,
    tip: f64,
    mid: f64,
    height: f64,
    width: f64,
    color: Color,
) {
    let mut path = crate::drawing::BezPath::new();
    path.move_to((start, mid - height));
    path.line_to((tip, mid));
    path.line_to((start, mid + height));
    let mut drawing = crate::drawing::Drawing::default();
    drawing.stroke(path, color, width);
    cx.draw(drawing);
}
