//! Source-list widgets, based on MyGO ui/sidebar.go at 74c3f26d.
use crate::{WidgetRole, prelude::*};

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
        .shrink(0.)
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
                button_base(cx, title)
                    .tab_stop(false)
                    .keep_pointer_focus()
                    .width_percent(100.)
                    .min_width(0.)
                    .padding_x(m.space(2))
                    .padding_y(m.space(1))
                    .align(Align::Center)
                    .radius(m.radius as f32)
                    .tree_depth(depth)
                    .semantic_role(WidgetRole::TreeItem)
                    .disclosure_children(open, |cx, shown| {
                        title_text(cx);
                        let hovered = cx.hovered();
                        let direction = cx
                            .engine
                            .node(cx.parent)
                            .map_or(Direction::Ltr, |node| node.style.layout.direction);
                        let angle = cx.animate(
                            "sidebar-section",
                            if shown {
                                std::f32::consts::FRAC_PI_2
                            } else {
                                0.
                            },
                            std::time::Duration::from_millis(150),
                        );
                        super::disclosure::disclosure_chevron(
                            cx,
                            m.space(4).into(),
                            angle,
                            direction,
                            Color::Muted,
                            hovered,
                        );
                    });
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
        .align(Align::Center)
        .min_width(0.)
        .min_height(0.)
        .shrink(0.)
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
    sidebar_row(cx, label, selected, icon, |_| {})
}

/// Choose a sidebar item by its stable application ID. Returns true only on a new choice.
pub fn sidebar_choice(
    cx: &mut UiContext,
    id: &str,
    selected: &mut String,
    label: &str,
    icon: Option<&crate::SvgAsset>,
) -> bool {
    sidebar_choice_with(cx, id, selected, label, icon, |_| {})
}

/// A bound sidebar item with trailing content, such as an unread-count badge.
pub fn sidebar_choice_with(
    cx: &mut UiContext,
    id: &str,
    selected: &mut String,
    label: &str,
    icon: Option<&crate::SvgAsset>,
    trailing: impl FnOnce(&mut UiContext),
) -> bool {
    let mut hash = crate::macro_support::StableHasher::new();
    hash.write(id.as_bytes());
    let chosen = selected == id;
    let response = cx.keyed(hash.finish(), |cx| {
        sidebar_row(cx, label, chosen, icon, trailing)
    });
    if response.clicked() && !chosen {
        id.clone_into(selected);
        cx.request_rebuild();
        true
    } else {
        false
    }
}

fn sidebar_row(
    cx: &mut UiContext,
    label: &str,
    selected: bool,
    asset: Option<&crate::SvgAsset>,
    trailing: impl FnOnce(&mut UiContext),
) -> crate::Response {
    let m = cx.theme().metrics;
    sidebar_entry(cx, label, selected)
        .children(|cx| {
            if let Some(asset) = asset {
                let color = if selected && cx.inherited.foreground == Color::OnAccent {
                    Color::OnAccent
                } else {
                    Color::Accent
                };
                icon(cx, asset).font_size(16).color(color);
            }
            text(cx, label)
                .font_size(m.font_size)
                .weight(400)
                .ellipsis(true)
                .min_width(0.)
                .grow(1.);
            trailing(cx);
        })
        .response
}
