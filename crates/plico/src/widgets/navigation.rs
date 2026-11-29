//! Navigation paths ported from MyGO's `ui` package.
use crate::WidgetRole;
mod history;
use crate::prelude::*;
pub use history::{back_button, forward_button};

/// A path of items separated by chevrons (MyGO `Breadcrumbs`): every item
/// but the last is a link, and a click sets `chosen` to its index. The last
/// item is where the user is, so it is plain text rather than a link.
/// Returns true when a parent is activated, including repeat activations, or the choice is clamped.
///
/// The trail is a navigation landmark and the last item is announced as the
/// current page. Long labels shorten to fit the available width.
///
/// ```text
/// let path = ["Macintosh HD", "Users", "ada", "Documents"];
/// if breadcrumbs(cx, &path, &mut chosen) {
///     open(&path[..=chosen]);
/// }
/// ```
pub fn breadcrumbs(cx: &mut UiContext, items: &[&str], chosen: &mut usize) -> bool {
    let label = cx.tr("breadcrumbs", "Breadcrumbs");
    breadcrumbs_named(cx, label.as_ref(), items, chosen)
}

/// A breadcrumb trail with a caller-provided accessible landmark name.
pub fn breadcrumbs_named(
    cx: &mut UiContext,
    label: &str,
    items: &[&str],
    chosen: &mut usize,
) -> bool {
    if items.is_empty() {
        return false;
    }
    let before = *chosen;
    *chosen = before.min(items.len() - 1);
    let m = cx.theme().metrics;
    let half_space = f32::from(m.spacing) * 0.5;
    let direction = cx.inherited.layout.direction;
    let mut activated = false;
    row(cx)
        .gap(half_space)
        .min_width(0.)
        .align(Align::Center)
        .direction(direction)
        .semantic_role(WidgetRole::Navigation)
        .aria_label(label)
        .children(|cx| {
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    row(cx)
                        .key(index * 2 - 1)
                        .width(m.space(3))
                        .height(m.space(3))
                        .shrink(0.)
                        .semantic_hidden(true)
                        .children(|cx| {
                            let size = f32::from(m.space(3));
                            let mid = f64::from(size) * 0.5;
                            let dy = f64::from(size) / 3.;
                            let dx = if direction == Direction::Rtl { -dy } else { dy } * 0.5;
                            draw_chevron(cx, mid - dx, mid + dx, mid, dy, 1.2, Color::Muted);
                        });
                }
                if index + 1 == items.len() {
                    let _ = text(cx, *item)
                        .key(index * 2)
                        .padding_x(half_space * 3.)
                        .padding_y(half_space)
                        .min_width(m.space(6))
                        .shrink(0.5)
                        .font_size(m.font_size)
                        .weight(500)
                        .color(Color::Foreground)
                        .ellipsis(true)
                        .aria_current_page();
                    continue;
                }
                let response = link_base(cx, item)
                    .key(index * 2)
                    .padding_x(half_space * 3.)
                    .padding_y(half_space)
                    .radius(m.radius as f32)
                    .min_width(m.space(6))
                    .shrink(1.)
                    .hover_background(Color::ControlHover)
                    .children(|cx| {
                        let _ = text(cx, *item)
                            .font_size(m.font_size)
                            .color(Color::Muted)
                            .min_width(0.)
                            .ellipsis(true)
                            .semantic_hidden();
                    })
                    .response;
                if response.clicked() {
                    *chosen = index;
                    activated = true;
                }
            }
        });
    activated || *chosen != before
}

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
