//! Navigation paths ported from MyGO's `ui` package.
use crate::WidgetRole;
use crate::icons;
use crate::prelude::*;

/// A path of items separated by chevrons (MyGO `Breadcrumbs`): every item
/// but the last is a link, and a click sets `chosen` to its index. The last
/// item is where the user is, so it is plain text rather than a link.
/// Returns whether the choice changed this frame.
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
    let chevron = match direction {
        crate::Direction::Ltr => &icons::CHEVRON_RIGHT,
        crate::Direction::Rtl => &icons::CHEVRON_LEFT,
    };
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
                        .shrink(0.)
                        .justify(Justify::Center)
                        .semantic_hidden(true)
                        .children(|cx| {
                            let size = f32::from(m.space(3));
                            let _ = svg(cx, chevron).size(size, size).color(Color::Muted);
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
                }
            }
        });
    *chosen != before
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

/// A "Back" button for a [`crate::Router`] (MyGO `BackButton`), disabled at
/// the oldest history entry. Clicking it goes back.
pub fn back_button<R: Copy + Eq>(
    cx: &mut UiContext,
    router: &mut crate::Router<R>,
) -> crate::Response {
    let response = button(cx)
        .icon(&icons::CHEVRON_LEFT)
        .aria_label("Back")
        .ghost()
        .disabled(!router.can_back())
        .response();
    if response.clicked() {
        router.back();
    }
    response
}

/// A "Forward" button for a [`crate::Router`] (MyGO `ForwardButton`), disabled
/// at the newest history entry. Clicking it goes forward.
pub fn forward_button<R: Copy + Eq>(
    cx: &mut UiContext,
    router: &mut crate::Router<R>,
) -> crate::Response {
    let response = button(cx)
        .icon(&icons::CHEVRON_RIGHT)
        .aria_label("Forward")
        .ghost()
        .disabled(!router.can_forward())
        .response();
    if response.clicked() {
        router.forward();
    }
    response
}
