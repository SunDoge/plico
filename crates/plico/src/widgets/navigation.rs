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

/// A source-list sidebar (MyGO `Sidebar`): a scrolling column with the tree
/// role. Give it a width and a bounded height, then declare sections and
/// items inside it; the application owns the chosen item.
///
/// The sidebar is one Tab stop and exposes its selected row as its active item. Up/Down/Home/End and
/// buffered prefix typing move to and activate another item; section headers
/// remain pointer/assistive-technology disclosures rather than list choices.
///
/// ```text
/// sidebar(cx).width(220.).height(320.) + |cx| {
///     sidebar_section(cx, "Mailboxes", Some(&mut open), |cx| {
///         if sidebar_item(cx, "Inbox", mailbox == "inbox", None).clicked() {
///             mailbox = "inbox".into();
///         }
///     });
/// };
/// ```
pub fn sidebar<'u, 'e>(cx: &'u mut UiContext<'e>) -> crate::Layout<'u, 'e> {
    let m = cx.theme().metrics;
    column(cx)
        .padding(m.spacing as f32 * 2.5)
        .gap(m.spacing as f32 * 0.5)
        .background(Color::Surface)
        .align(Align::Stretch)
        .clip(true)
        .scroll_y(true)
        .sidebar_root()
}

fn sidebar_scope(cx: &UiContext<'_>) -> (Option<crate::Entity>, usize) {
    let mut depth = 0;
    for entity in std::iter::successors(Some(cx.parent), |&id| cx.engine.parent(id)) {
        if let Some(node) = cx.engine.node(entity) {
            if node.style.role == Some(WidgetRole::Tree) {
                return if node.style.sidebar_owner {
                    (Some(entity), depth)
                } else {
                    (None, 0)
                };
            }
            if node.style.role == Some(WidgetRole::Group) && node.style.tree_depth.is_some() {
                depth += 1;
            }
        }
    }
    (None, 0)
}

/// A section of a [`sidebar`] (MyGO `SidebarSection`).
/// With an `open` binding, the title toggles the section by pointer or accessibility action.
pub fn sidebar_section(
    cx: &mut UiContext,
    title: &str,
    mut open: Option<&mut bool>,
    content: impl FnOnce(&mut UiContext),
) {
    let m = cx.theme().metrics;
    let spacing = f32::from(m.spacing);
    let (_, depth) = sidebar_scope(cx);
    let above = cx
        .engine
        .nodes
        .get(cx.parent)
        .is_some_and(|node| node.declared_children > 0);
    column(cx)
        .semantic_role(WidgetRole::Group)
        .tree_depth(depth)
        .gap(spacing * 0.5)
        .margin_top(if above { m.space(3) } else { 0 })
        .shrink(0.)
        .children(|cx| {
            let title_text = |cx: &mut UiContext<'_>| {
                text(cx, title)
                    .font_size(m.font_size.saturating_sub(1))
                    .weight(600)
                    .color(Color::Muted)
                    .grow(1.)
                    .min_width(0.)
                    .ellipsis(true)
                    .semantic_hidden();
            };
            if let Some(open) = open.as_deref_mut() {
                let response = button_base(cx, title)
                    .tab_stop(false)
                    .keep_pointer_focus()
                    .width_percent(100.)
                    .min_width(0.)
                    .padding_x(m.space(2))
                    .padding_y(m.space(1))
                    .align(Align::Center)
                    .radius(m.radius as f32)
                    .expanded(*open)
                    .tree_depth(depth)
                    .semantic_role(WidgetRole::TreeItem)
                    .children(|cx| {
                        title_text(cx);
                        let hovered = cx.hovered();
                        let direction = cx
                            .engine
                            .node(cx.parent)
                            .map_or(Direction::Ltr, |node| node.style.layout.direction);
                        let angle = cx.animate(
                            "sidebar-section",
                            if *open {
                                std::f32::consts::FRAC_PI_2
                            } else {
                                0.
                            },
                            std::time::Duration::from_millis(150),
                        );
                        super::outline::disclosure_chevron(
                            cx,
                            m.space(4).into(),
                            angle,
                            direction,
                            Color::Muted,
                            hovered,
                        );
                    })
                    .response;
                if response.clicked() {
                    *open = !*open;
                    cx.request_rebuild();
                }
            } else {
                row(cx)
                    .width_percent(100.)
                    .min_width(0.)
                    .align(Align::Center)
                    .padding_x(m.space(2))
                    .padding_y(m.space(1))
                    .semantic_role(WidgetRole::TreeItem)
                    .tree_depth(depth)
                    .aria_label(title)
                    .children(title_text);
            }
            if open.as_deref().copied().unwrap_or(true) {
                content(cx);
            }
        });
}

/// A focus-aware sidebar row for custom icon and label content.
pub fn sidebar_entry<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<std::borrow::Cow<'t, str>>,
    selected: bool,
) -> crate::ButtonBase<'u, 'e, 't> {
    let (in_sidebar, depth) = sidebar_scope(cx);
    super::nav_entry(cx, label, selected)
        .min_width(0.)
        .tab_stop(in_sidebar.is_none())
        .tree_depth(depth)
        .semantic_role(WidgetRole::TreeItem)
}

/// One item of a [`sidebar`] (MyGO `SidebarItem`): an icon (optional) and a
/// single-line label. The chosen row uses an accent face during keyboard
/// navigation and a neutral face for pointer selection.
/// It carries the tree-item role and its selected state; the
/// declaration site owns the choice on [`crate::Response::clicked`].
pub fn sidebar_item(
    cx: &mut UiContext,
    label: &str,
    selected: bool,
    icon: Option<&crate::SvgAsset>,
) -> crate::Response {
    let m = cx.theme().metrics;
    let keyboard_selection = selected
        && sidebar_scope(cx)
            .0
            .is_some_and(|owner| cx.engine.focus_visible_at(owner));
    sidebar_entry(cx, label, selected)
        .children(|cx| {
            if let Some(asset) = icon {
                svg(cx, asset).size(16., 16.).color(if keyboard_selection {
                    Color::OnAccent
                } else {
                    Color::Accent
                });
            }
            let _ = text(cx, label)
                .font_size(m.font_size)
                .weight(400)
                .ellipsis(true)
                .min_width(0.)
                .grow(1.);
        })
        .response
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
